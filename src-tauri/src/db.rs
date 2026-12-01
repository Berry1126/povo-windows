use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{Local, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::dpapi;
use crate::models::{
    calculate_suspension_forecast, AccountSecretPayload, AccountSummary, ActiveTopping,
    AppSettings, BillsDocument, PlanUsage, ProfileWebInfo, PurchaseRecord, SuspensionRule,
};

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("DPAPI error: {0}")]
    Dpapi(#[from] dpapi::DpapiError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open_default() -> Result<Self, DbError> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("povo-windows");
        std::fs::create_dir_all(&dir)?;
        Self::open_at(&dir.join("povo.db"))
    }

    pub fn open_at(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            ",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS accounts_secrets (
                id TEXT PRIMARY KEY,
                nickname TEXT,
                display_order INTEGER NOT NULL DEFAULT 0,
                encrypted_payload TEXT NOT NULL,
                needs_relogin INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS account_cache (
                account_id TEXT PRIMARY KEY REFERENCES accounts_secrets(id) ON DELETE CASCADE,
                msisdn TEXT,
                email TEXT,
                full_name TEXT,
                plan_name TEXT,
                sin TEXT,
                account_status TEXT,
                activated_at TEXT,
                referral_code TEXT,
                usage_json TEXT,
                active_toppings_json TEXT,
                purchases_json TEXT,
                bills_json TEXT,
                profile_web_json TEXT,
                last_refreshed_at INTEGER,
                last_bills_refreshed_at INTEGER,
                last_error TEXT
            );

            CREATE TABLE IF NOT EXISTS suspension_rules (
                account_id TEXT PRIMARY KEY REFERENCES accounts_secrets(id) ON DELETE CASCADE,
                expiry_date TEXT NOT NULL,
                notified_for TEXT,
                updated_at_epoch_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS notification_dedup (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn upsert_account_secret(
        &self,
        id: &str,
        nickname: Option<&str>,
        payload: &AccountSecretPayload,
        needs_relogin: bool,
    ) -> Result<(), DbError> {
        let raw_json = serde_json::to_string(payload)?;
        let encrypted = dpapi::protect_string(&raw_json)?;
        let now = Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();

        let existing: Option<i64> = conn
            .query_row(
                "SELECT display_order FROM accounts_secrets WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(_order) = existing {
            conn.execute(
                "UPDATE accounts_secrets
                 SET nickname = COALESCE(?2, nickname),
                     encrypted_payload = ?3,
                     needs_relogin = ?4,
                     updated_at_ms = ?5
                 WHERE id = ?1",
                params![id, nickname, encrypted, needs_relogin as i64, now],
            )?;
        } else {
            let next_order: i64 = conn.query_row(
                "SELECT COALESCE(MAX(display_order), -1) + 1 FROM accounts_secrets",
                [],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO accounts_secrets
                 (id, nickname, display_order, encrypted_payload, needs_relogin, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    id,
                    nickname,
                    next_order,
                    encrypted,
                    needs_relogin as i64,
                    now
                ],
            )?;
        }
        Ok(())
    }

    pub fn get_account_secret(&self, id: &str) -> Result<Option<AccountSecretPayload>, DbError> {
        let conn = self.conn.lock().unwrap();
        let encrypted: Option<String> = conn
            .query_row(
                "SELECT encrypted_payload FROM accounts_secrets WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        match encrypted {
            Some(cipher) => {
                let plain = dpapi::unprotect_string(&cipher)?;
                Ok(Some(serde_json::from_str(&plain)?))
            }
            None => Ok(None),
        }
    }

    pub fn list_account_ids(&self) -> Result<Vec<String>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT id FROM accounts_secrets ORDER BY display_order ASC, created_at_ms ASC")?;
        let ids = stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(ids)
    }

    pub fn set_account_nickname(&self, id: &str, nickname: Option<&str>) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        let clean = nickname.map(str::trim).filter(|s| !s.is_empty());
        conn.execute(
            "UPDATE accounts_secrets SET nickname = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![id, clean, Utc::now().timestamp_millis()],
        )?;
        Ok(())
    }

    pub fn set_needs_relogin(&self, id: &str, needs_relogin: bool) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE accounts_secrets SET needs_relogin = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![id, needs_relogin as i64, Utc::now().timestamp_millis()],
        )?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM accounts_secrets WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn save_account_cache(
        &self,
        id: &str,
        msisdn: Option<&str>,
        email: Option<&str>,
        full_name: Option<&str>,
        plan_name: Option<&str>,
        sin: Option<&str>,
        account_status: Option<&str>,
        activated_at: Option<&str>,
        referral_code: Option<&str>,
        usage: Option<&PlanUsage>,
        active_toppings: Option<&[ActiveTopping]>,
        purchases: Option<&[PurchaseRecord]>,
        bills: Option<&BillsDocument>,
        profile_web: Option<&ProfileWebInfo>,
        last_refreshed_at: Option<i64>,
        last_bills_refreshed_at: Option<i64>,
        last_error: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();

        let usage_json = usage.map(serde_json::to_string).transpose()?;
        let toppings_json = active_toppings.map(serde_json::to_string).transpose()?;
        let purchases_json = purchases.map(serde_json::to_string).transpose()?;
        let bills_json = bills.map(serde_json::to_string).transpose()?;
        let profile_json = profile_web.map(serde_json::to_string).transpose()?;

        conn.execute(
            "INSERT INTO account_cache (
                account_id, msisdn, email, full_name, plan_name, sin, account_status,
                activated_at, referral_code, usage_json, active_toppings_json,
                purchases_json, bills_json, profile_web_json, last_refreshed_at,
                last_bills_refreshed_at, last_error
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(account_id) DO UPDATE SET
                msisdn = COALESCE(excluded.msisdn, account_cache.msisdn),
                email = COALESCE(excluded.email, account_cache.email),
                full_name = COALESCE(excluded.full_name, account_cache.full_name),
                plan_name = COALESCE(excluded.plan_name, account_cache.plan_name),
                sin = COALESCE(excluded.sin, account_cache.sin),
                account_status = COALESCE(excluded.account_status, account_cache.account_status),
                activated_at = COALESCE(excluded.activated_at, account_cache.activated_at),
                referral_code = COALESCE(excluded.referral_code, account_cache.referral_code),
                usage_json = COALESCE(excluded.usage_json, account_cache.usage_json),
                active_toppings_json = COALESCE(excluded.active_toppings_json, account_cache.active_toppings_json),
                purchases_json = COALESCE(excluded.purchases_json, account_cache.purchases_json),
                bills_json = COALESCE(excluded.bills_json, account_cache.bills_json),
                profile_web_json = COALESCE(excluded.profile_web_json, account_cache.profile_web_json),
                last_refreshed_at = COALESCE(excluded.last_refreshed_at, account_cache.last_refreshed_at),
                last_bills_refreshed_at = COALESCE(excluded.last_bills_refreshed_at, account_cache.last_bills_refreshed_at),
                last_error = excluded.last_error",
            params![
                id,
                msisdn,
                email,
                full_name,
                plan_name,
                sin,
                account_status,
                activated_at,
                referral_code,
                usage_json,
                toppings_json,
                purchases_json,
                bills_json,
                profile_json,
                last_refreshed_at,
                last_bills_refreshed_at,
                last_error
            ],
        )?;
        Ok(())
    }

    pub fn set_account_error(&self, id: &str, err: Option<&str>) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO account_cache (account_id, last_error) VALUES (?1, ?2)
             ON CONFLICT(account_id) DO UPDATE SET last_error = excluded.last_error",
            params![id, err],
        )?;
        Ok(())
    }

    pub fn set_suspension_rule(&self, id: &str, expiry_date: &str) -> Result<(), DbError> {
        let now = Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO suspension_rules (account_id, expiry_date, notified_for, updated_at_epoch_ms)
             VALUES (?1, ?2, NULL, ?3)
             ON CONFLICT(account_id) DO UPDATE SET
                expiry_date = excluded.expiry_date,
                notified_for = CASE
                    WHEN suspension_rules.expiry_date = excluded.expiry_date THEN suspension_rules.notified_for
                    ELSE NULL
                END,
                updated_at_epoch_ms = excluded.updated_at_epoch_ms",
            params![id, expiry_date.trim(), now],
        )?;
        Ok(())
    }

    pub fn clear_suspension_rule(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM suspension_rules WHERE account_id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn mark_suspension_notified(&self, id: &str, suspends_on: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE suspension_rules SET notified_for = ?2 WHERE account_id = ?1",
            params![id, suspends_on],
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountSummary>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "
            SELECT
                s.id,
                s.nickname,
                s.needs_relogin,
                c.msisdn,
                c.email,
                c.full_name,
                c.plan_name,
                c.sin,
                c.account_status,
                c.activated_at,
                c.referral_code,
                c.usage_json,
                c.active_toppings_json,
                c.purchases_json,
                c.bills_json,
                c.profile_web_json,
                c.last_refreshed_at,
                c.last_bills_refreshed_at,
                c.last_error,
                r.expiry_date,
                r.notified_for,
                r.updated_at_epoch_ms
            FROM accounts_secrets s
            LEFT JOIN account_cache c ON c.account_id = s.id
            LEFT JOIN suspension_rules r ON r.account_id = s.id
            ORDER BY s.display_order ASC, s.created_at_ms ASC
            ",
        )?;

        let today = Local::now().date_naive();
        let rows = stmt.query_map([], |row| {
            let usage_json: Option<String> = row.get(11)?;
            let toppings_json: Option<String> = row.get(12)?;
            let purchases_json: Option<String> = row.get(13)?;
            let bills_json: Option<String> = row.get(14)?;
            let profile_json: Option<String> = row.get(15)?;
            let expiry_date: Option<String> = row.get(19)?;
            let notified_for: Option<String> = row.get(20)?;
            let rule_updated: Option<i64> = row.get(21)?;

            let usage = usage_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<PlanUsage>(s).ok());
            let active_toppings = toppings_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<ActiveTopping>>(s).ok())
                .unwrap_or_default();
            let purchases = purchases_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<PurchaseRecord>>(s).ok())
                .unwrap_or_default();
            let bills = bills_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<BillsDocument>(s).ok());
            let profile_web = profile_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<ProfileWebInfo>(s).ok());

            let suspension_rule = expiry_date.as_ref().map(|exp| SuspensionRule {
                expiry_date: exp.clone(),
                notified_for,
                updated_at_epoch_ms: rule_updated.unwrap_or(0),
            });
            let suspension_forecast = expiry_date
                .as_deref()
                .and_then(|exp| calculate_suspension_forecast(exp, today));

            Ok(AccountSummary {
                id: row.get(0)?,
                nickname: row.get(1)?,
                needs_relogin: row.get::<_, i64>(2)? != 0,
                msisdn: row.get(3)?,
                email: row.get(4)?,
                full_name: row.get(5)?,
                plan_name: row.get(6)?,
                sin: row.get(7)?,
                account_status: row.get(8)?,
                activated_at: row.get(9)?,
                referral_code: row.get(10)?,
                usage,
                active_toppings,
                purchases,
                bills,
                profile_web,
                last_refreshed_at: row.get(16)?,
                last_bills_refreshed_at: row.get(17)?,
                last_error: row.get(18)?,
                suspension_rule,
                suspension_forecast,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn get_account(&self, id: &str) -> Result<Option<AccountSummary>, DbError> {
        Ok(self.list_accounts()?.into_iter().find(|a| a.id == id))
    }

    pub fn get_settings(&self) -> Result<AppSettings, DbError> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match val {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), DbError> {
        let json = serde_json::to_string(settings)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO app_settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json],
        )?;
        Ok(())
    }

    pub fn get_notification_dedup(&self, key: &str) -> Result<Option<String>, DbError> {
        let conn = self.conn.lock().unwrap();
        Ok(conn
            .query_row(
                "SELECT value FROM notification_dedup WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_notification_dedup(&self, key: &str, value: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO notification_dedup (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_secret_and_manual_suspension_rule_survive_cache_updates() {
        let db = Database::open_in_memory().expect("db");
        let secret = AccountSecretPayload {
            auth_token: Some("tok-123".into()),
            device_id: "dev-1".into(),
            sin: Some("sin-1".into()),
            pin_token: None,
            identifier: Some("user@example.invalid".into()),
        };
        db.upsert_account_secret("acc-1", Some("サブ回線"), &secret, false)
            .expect("insert secret");
        db.set_suspension_rule("acc-1", "2026-08-31")
            .expect("set rule");

        db.save_account_cache(
            "acc-1",
            Some("09000000001"),
            Some("user@example.invalid"),
            Some("山田 太郎"),
            Some("povo2.0"),
            Some("sin-1"),
            Some("ACTIVE"),
            Some("2025-01-01"),
            Some("REF123"),
            None,
            None,
            None,
            None,
            None,
            Some(1_700_000_000_000),
            None,
            None,
        )
        .expect("cache");

        // Second cache update without msisdn preserves prior msisdn and manual 180-day rule.
        db.save_account_cache(
            "acc-1",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(1_700_000_500_000),
            None,
            None,
        )
        .expect("second cache");

        let loaded_secret = db.get_account_secret("acc-1").unwrap().unwrap();
        assert_eq!(loaded_secret.auth_token.as_deref(), Some("tok-123"));

        let acc = db.get_account("acc-1").unwrap().unwrap();
        assert_eq!(acc.msisdn.as_deref(), Some("09000000001"));
        assert_eq!(acc.nickname.as_deref(), Some("サブ回線"));
        assert_eq!(
            acc.suspension_rule.as_ref().map(|r| r.expiry_date.as_str()),
            Some("2026-08-31")
        );
        assert!(acc.suspension_forecast.is_some());
    }
}
