use serde::Serialize;

use crate::models::{format_kb, AccountSummary};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportAccountRow {
    id: String,
    nickname: Option<String>,
    msisdn: Option<String>,
    email: Option<String>,
    plan_name: Option<String>,
    account_status: Option<String>,
    activated_at: Option<String>,
    referral_code: Option<String>,
    total_left_kb: Option<f64>,
    total_left_formatted: Option<String>,
    active_toppings_count: usize,
    suspension_expiry_date: Option<String>,
    suspends_on: Option<String>,
    suspension_days_left: Option<i64>,
    needs_relogin: bool,
    last_refreshed_at: Option<i64>,
}

impl From<&AccountSummary> for ExportAccountRow {
    fn from(a: &AccountSummary) -> Self {
        let total_left_kb = a.usage.as_ref().map(|u| u.total_left_kb);
        Self {
            id: a.id.clone(),
            nickname: a.nickname.clone(),
            msisdn: a.msisdn.clone(),
            email: a.email.clone(),
            plan_name: a.plan_name.clone(),
            account_status: a.account_status.clone(),
            activated_at: a.activated_at.clone(),
            referral_code: a.referral_code.clone(),
            total_left_kb,
            total_left_formatted: total_left_kb.map(format_kb),
            active_toppings_count: a.active_toppings.len(),
            suspension_expiry_date: a
                .suspension_rule
                .as_ref()
                .map(|r| r.expiry_date.clone()),
            suspends_on: a
                .suspension_forecast
                .as_ref()
                .map(|f| f.suspends_on.clone()),
            suspension_days_left: a.suspension_forecast.as_ref().map(|f| f.days_left),
            needs_relogin: a.needs_relogin,
            last_refreshed_at: a.last_refreshed_at,
        }
    }
}

pub fn export_accounts_json(accounts: &[AccountSummary]) -> Result<String, serde_json::Error> {
    let rows: Vec<ExportAccountRow> = accounts.iter().map(ExportAccountRow::from).collect();
    serde_json::to_string_pretty(&rows)
}

fn csv_escape(field: &str) -> String {
    let needs_quotes =
        field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r');
    let safe_leading = if field.starts_with('=')
        || field.starts_with('+')
        || field.starts_with('-')
        || field.starts_with('@')
    {
        format!("'{}", field)
    } else {
        field.to_string()
    };
    if needs_quotes {
        format!("\"{}\"", safe_leading.replace('"', "\"\""))
    } else {
        safe_leading
    }
}

pub fn export_accounts_csv(accounts: &[AccountSummary]) -> String {
    let mut lines = Vec::with_capacity(accounts.len() + 1);
    lines.push(
        [
            "id",
            "nickname",
            "msisdn",
            "email",
            "planName",
            "status",
            "activatedAt",
            "referralCode",
            "totalLeftKb",
            "totalLeftFormatted",
            "activeToppingsCount",
            "suspensionExpiryDate",
            "suspendsOn",
            "suspensionDaysLeft",
            "needsRelogin",
            "lastRefreshedAt",
        ]
        .join(","),
    );

    for acc in accounts {
        let row = ExportAccountRow::from(acc);
        let cols = [
            csv_escape(&row.id),
            csv_escape(row.nickname.as_deref().unwrap_or("")),
            csv_escape(row.msisdn.as_deref().unwrap_or("")),
            csv_escape(row.email.as_deref().unwrap_or("")),
            csv_escape(row.plan_name.as_deref().unwrap_or("")),
            csv_escape(row.account_status.as_deref().unwrap_or("")),
            csv_escape(row.activated_at.as_deref().unwrap_or("")),
            csv_escape(row.referral_code.as_deref().unwrap_or("")),
            row.total_left_kb
                .map(|v| format!("{:.2}", v))
                .unwrap_or_default(),
            csv_escape(row.total_left_formatted.as_deref().unwrap_or("")),
            row.active_toppings_count.to_string(),
            csv_escape(row.suspension_expiry_date.as_deref().unwrap_or("")),
            csv_escape(row.suspends_on.as_deref().unwrap_or("")),
            row.suspension_days_left
                .map(|d| d.to_string())
                .unwrap_or_default(),
            row.needs_relogin.to_string(),
            row.last_refreshed_at
                .map(|t| t.to_string())
                .unwrap_or_default(),
        ];
        lines.push(cols.join(","));
    }

    // UTF-8 BOM for clean Excel opening on Windows
    format!("\u{FEFF}{}\r\n", lines.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_excludes_secrets_and_escapes_csv() {
        let acc = AccountSummary {
            id: "id-1".into(),
            nickname: Some("メイン,回線".into()),
            msisdn: Some("09000000001".into()),
            email: Some("a@example.invalid".into()),
            full_name: Some("Secret Name".into()),
            plan_name: Some("povo2.0".into()),
            sin: Some("sin-secret-999".into()),
            account_status: Some("ACTIVE".into()),
            activated_at: Some("2025-01-01".into()),
            referral_code: Some("REF1".into()),
            needs_relogin: false,
            last_refreshed_at: Some(1234567890),
            last_bills_refreshed_at: None,
            last_error: None,
            usage: None,
            active_toppings: vec![],
            purchases: vec![],
            bills: None,
            profile_web: None,
            suspension_rule: None,
            suspension_forecast: None,
        };
        let json = export_accounts_json(&[acc.clone()]).unwrap();
        assert!(!json.contains("auth_token"));
        assert!(!json.contains("device_id"));
        assert!(!json.contains("sin-secret-999"));

        let csv = export_accounts_csv(&[acc]);
        assert!(csv.contains("\"メイン,回線\""));
        assert!(!csv.contains("sin-secret-999"));
    }
}
