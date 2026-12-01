use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use povo_core::{AuthChallenge, PovoClient, PovoError, UserProfile};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};

use crate::db::{Database, DbError};
use crate::models::{
    AccountSecretPayload, AccountSummary, ActiveTopping, BillsDocument, LoginCompleteResult,
    LoginWizardStartResult, OtpSentResult, PlanUsage, ProfileWebInfo, PurchaseExecutionResult,
    PurchaseRecord, ToppingOrderResult, ToppingSection,
};
use crate::parsers;

pub const APP_VERSION: &str = "1.69.0-JP";
pub const USER_AGENT: &str = "okhttp/4.12.0";
pub const ISD_CODE_JP: &str = "81";
const BILLS_THROTTLE_MS: i64 = 55 * 60 * 1000;
const MAX_CONCURRENT_ACCOUNTS: usize = 3;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("Account not found: {0}")]
    NotFound(String),
    #[error("Login session expired or missing: {0}")]
    InvalidWizard(String),
    #[error("Order already in progress for this account")]
    OrderInFlight,
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("{0}")]
    Povo(#[from] PovoError),
    #[error("Internal task error: {0}")]
    Join(#[from] tokio::task::JoinError),
}

impl From<ServiceError> for String {
    fn from(err: ServiceError) -> Self {
        err.to_string()
    }
}

pub fn generate_device_id() -> String {
    let u = uuid::Uuid::new_v4();
    u.as_bytes().iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn build_povo_client(device_id: &str, auth_token: Option<&str>, sin: Option<&str>) -> Arc<PovoClient> {
    let client = PovoClient::new(device_id.to_string(), APP_VERSION.to_string());
    client.set_user_agent(USER_AGENT.to_string());
    if let Some(tok) = auth_token {
        if !tok.trim().is_empty() {
            client.set_auth_token(tok.to_string());
        }
    }
    if let Some(s) = sin {
        if !s.trim().is_empty() {
            client.set_service_instance_number(Some(s.to_string()));
        }
    }
    client
}

struct WizardSession {
    client: Arc<PovoClient>,
    device_id: String,
    identifier: String,
    email: Option<String>,
    phone_no: Option<String>,
    existing_account_id: Option<String>,
    pin_token: Option<String>,
}

struct CachedClientEntry {
    device_id: String,
    client: Arc<PovoClient>,
}

pub struct PovoService {
    pub db: Arc<Database>,
    clients: Mutex<HashMap<String, CachedClientEntry>>,
    account_locks: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    refresh_semaphore: Arc<Semaphore>,
    in_flight_orders: Mutex<HashSet<String>>,
    wizards: Mutex<HashMap<String, WizardSession>>,
}

impl PovoService {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            clients: Mutex::new(HashMap::new()),
            account_locks: Mutex::new(HashMap::new()),
            refresh_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_ACCOUNTS)),
            in_flight_orders: Mutex::new(HashSet::new()),
            wizards: Mutex::new(HashMap::new()),
        }
    }

    fn account_lock(&self, account_id: &str) -> Arc<AsyncMutex<()>> {
        let mut map = self.account_locks.lock().unwrap();
        map.entry(account_id.to_string())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }

    pub fn client_for_account(&self, account_id: &str) -> Result<Arc<PovoClient>, ServiceError> {
        let secret = self
            .db
            .get_account_secret(account_id)?
            .ok_or_else(|| ServiceError::NotFound(account_id.to_string()))?;

        let mut clients = self.clients.lock().unwrap();
        if let Some(entry) = clients.get(account_id) {
            if entry.device_id == secret.device_id {
                return Ok(entry.client.clone());
            }
        }
        let client = build_povo_client(
            &secret.device_id,
            secret.auth_token.as_deref(),
            secret.sin.as_deref(),
        );
        clients.insert(
            account_id.to_string(),
            CachedClientEntry {
                device_id: secret.device_id,
                client: client.clone(),
            },
        );
        Ok(client)
    }

    pub fn invalidate_client(&self, account_id: &str) {
        self.clients.lock().unwrap().remove(account_id);
    }

    pub fn update_rotated_token(&self, account_id: &str, new_token: &str) -> Result<(), ServiceError> {
        if let Some(mut secret) = self.db.get_account_secret(account_id)? {
            secret.auth_token = Some(new_token.to_string());
            self.db
                .upsert_account_secret(account_id, None, &secret, false)?;
            if let Some(entry) = self.clients.lock().unwrap().get(account_id) {
                if entry.device_id == secret.device_id {
                    entry.client.set_auth_token(new_token.to_string());
                }
            }
        }
        Ok(())
    }

    pub async fn ensure_fresh_token(&self, account_id: &str) -> Result<Option<String>, ServiceError> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;
        let client = self.client_for_account(account_id)?;
        let now_sec = Utc::now().timestamp();
        let (has_token, exp) = {
            let c = client.clone();
            tokio::task::spawn_blocking(move || (c.auth_token().is_some(), c.expires_at())).await?
        };
        if should_refresh_token(exp, has_token, now_sec) {
            self.try_refresh_token(account_id, &client).await?;
        }
        let c = client.clone();
        Ok(tokio::task::spawn_blocking(move || c.auth_token()).await?)
    }

    // ---- Login Wizard ---------------------------------------------------

    pub async fn login_start(
        &self,
        email: Option<String>,
        phone_no: Option<String>,
        existing_account_id: Option<String>,
    ) -> Result<LoginWizardStartResult, ServiceError> {
        let clean_email = email.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let clean_phone = phone_no
            .map(|s| s.trim().replace('-', ""))
            .filter(|s| !s.is_empty());

        let device_id = if let Some(ref acc_id) = existing_account_id {
            self.db
                .get_account_secret(acc_id)?
                .map(|s| s.device_id)
                .unwrap_or_else(generate_device_id)
        } else {
            generate_device_id()
        };

        let client = build_povo_client(&device_id, None, None);
        let c_clone = client.clone();
        let e_clone = clean_email.clone();
        let p_clone = clean_phone.clone();
        let isd = p_clone.as_ref().map(|_| ISD_CODE_JP.to_string());

        let resp = tokio::task::spawn_blocking(move || {
            c_clone.request_login_action(e_clone, isd, p_clone, None)
        })
        .await??;

        let required_actions: Vec<String> = resp
            .actions
            .iter()
            .map(|a| format!("{:?}", a.action_type))
            .collect();

        let wizard_id = uuid::Uuid::new_v4().to_string();
        let identifier = clean_email
            .clone()
            .or_else(|| clean_phone.clone())
            .unwrap_or_default();

        self.wizards.lock().unwrap().insert(
            wizard_id.clone(),
            WizardSession {
                client,
                device_id,
                identifier,
                email: clean_email,
                phone_no: clean_phone,
                existing_account_id,
                pin_token: None,
            },
        );

        Ok(LoginWizardStartResult {
            wizard_id,
            required_actions,
            message: resp.message,
        })
    }

    pub async fn login_send_otp(
        &self,
        wizard_id: String,
        channel: String,
    ) -> Result<OtpSentResult, ServiceError> {
        let (client, email, phone_no) = {
            let guard = self.wizards.lock().unwrap();
            let session = guard
                .get(&wizard_id)
                .ok_or_else(|| ServiceError::InvalidWizard(wizard_id.clone()))?;
            (
                session.client.clone(),
                session.email.clone(),
                session.phone_no.clone(),
            )
        };

        let ch = channel.clone();
        let resp = tokio::task::spawn_blocking(move || match ch.as_str() {
            "email" => {
                let target = email.ok_or_else(|| {
                    PovoError::InvalidArgument("メールアドレスが未入力です".into())
                })?;
                client.send_email_otp(target)
            }
            "sms" => {
                let target = phone_no.ok_or_else(|| {
                    PovoError::InvalidArgument("電話番号が未入力です".into())
                })?;
                client.send_mobile_otp(ISD_CODE_JP.to_string(), target)
            }
            "verify_email" => {
                let target = phone_no.ok_or_else(|| {
                    PovoError::InvalidArgument("電話番号が未入力です".into())
                })?;
                client.verify_email_otp(ISD_CODE_JP.to_string(), target)
            }
            _ => Err(PovoError::InvalidArgument("不明なOTPチャネルです".into())),
        })
        .await??;

        Ok(OtpSentResult {
            auth_id: resp.auth_id,
            channel,
        })
    }

    pub async fn login_submit(
        &self,
        wizard_id: String,
        email_auth_id: Option<String>,
        email_otp: Option<String>,
        mobile_auth_id: Option<String>,
        mobile_otp: Option<String>,
    ) -> Result<LoginCompleteResult, ServiceError> {
        let (client, device_id, identifier, existing_account_id) = {
            let guard = self.wizards.lock().unwrap();
            let session = guard
                .get(&wizard_id)
                .ok_or_else(|| ServiceError::InvalidWizard(wizard_id.clone()))?;
            (
                session.client.clone(),
                session.device_id.clone(),
                session.identifier.clone(),
                session.existing_account_id.clone(),
            )
        };

        let email_challenge = match (email_auth_id, email_otp) {
            (Some(aid), Some(code)) if !code.trim().is_empty() => Some(AuthChallenge {
                auth_id: aid,
                otp_code: code.trim().to_string(),
                device_id: device_id.clone(),
            }),
            _ => None,
        };
        let mobile_challenge = match (mobile_auth_id, mobile_otp) {
            (Some(aid), Some(code)) if !code.trim().is_empty() => Some(AuthChallenge {
                auth_id: aid,
                otp_code: code.trim().to_string(),
                device_id: device_id.clone(),
            }),
            _ => None,
        };

        let c_clone = client.clone();
        let token_resp = tokio::task::spawn_blocking(move || {
            c_clone.login(email_challenge, mobile_challenge)
        })
        .await??;

        if let Some(pin_tok) = token_resp.pin_token.clone() {
            if let Some(session) = self.wizards.lock().unwrap().get_mut(&wizard_id) {
                session.pin_token = Some(pin_tok);
            }
            return Ok(LoginCompleteResult {
                account_id: existing_account_id.unwrap_or_default(),
                requires_pin: true,
            });
        }

        let account_id = self
            .finalize_logged_in_account(client, device_id, identifier, existing_account_id, token_resp.auth_token)
            .await?;
        self.wizards.lock().unwrap().remove(&wizard_id);

        Ok(LoginCompleteResult {
            account_id,
            requires_pin: false,
        })
    }

    pub async fn login_submit_pin(
        &self,
        wizard_id: String,
        pin: String,
    ) -> Result<LoginCompleteResult, ServiceError> {
        let (client, device_id, identifier, existing_account_id, pin_token) = {
            let guard = self.wizards.lock().unwrap();
            let session = guard
                .get(&wizard_id)
                .ok_or_else(|| ServiceError::InvalidWizard(wizard_id.clone()))?;
            let pin_token = session
                .pin_token
                .clone()
                .ok_or_else(|| PovoError::InvalidArgument("PINトークンが存在しません".into()))?;
            (
                session.client.clone(),
                session.device_id.clone(),
                session.identifier.clone(),
                session.existing_account_id.clone(),
                pin_token,
            )
        };

        let c_clone = client.clone();
        let token_resp =
            tokio::task::spawn_blocking(move || c_clone.validate_pin(pin_token, pin, None))
                .await??;

        let account_id = self
            .finalize_logged_in_account(client, device_id, identifier, existing_account_id, token_resp.auth_token)
            .await?;
        self.wizards.lock().unwrap().remove(&wizard_id);

        Ok(LoginCompleteResult {
            account_id,
            requires_pin: false,
        })
    }

    async fn finalize_logged_in_account(
        &self,
        client: Arc<PovoClient>,
        device_id: String,
        identifier: String,
        existing_account_id: Option<String>,
        auth_token: String,
    ) -> Result<String, ServiceError> {
        let account_id = existing_account_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let c_clone = client.clone();
        let profile = tokio::task::spawn_blocking(move || c_clone.get_profile()).await??;
        let sin = profile
            .telco_info
            .as_ref()
            .and_then(|t| t.service_instance_no.clone());

        let secret = AccountSecretPayload {
            auth_token: Some(auth_token),
            device_id: device_id.clone(),
            sin: sin.clone(),
            pin_token: None,
            identifier: Some(identifier),
        };
        self.db
            .upsert_account_secret(&account_id, None, &secret, false)?;

        {
            let mut map = self.clients.lock().unwrap();
            map.insert(
                account_id.clone(),
                CachedClientEntry {
                    device_id,
                    client: client.clone(),
                },
            );
        }

        // Persist initial profile fields and trigger initial full refresh.
        self.persist_profile_snapshot(&account_id, &profile)?;
        let _ = self.refresh_account(&account_id, true).await;
        Ok(account_id)
    }

    fn persist_profile_snapshot(
        &self,
        account_id: &str,
        profile: &UserProfile,
    ) -> Result<(), ServiceError> {
        let telco = profile.telco_info.as_ref();
        let msisdn = telco.and_then(|t| t.phone_no.clone());
        let email = profile
            .email
            .clone()
            .or_else(|| telco.and_then(|t| t.service_account_email.clone()));
        let full_name = telco
            .and_then(|t| t.customer_name.clone())
            .or_else(|| profile.first_name.clone());
        let plan_name = telco
            .and_then(|t| t.billing_info.as_ref())
            .and_then(|b| b.plan_name.clone());
        let sin = telco.and_then(|t| t.service_instance_no.clone());
        let status = telco.and_then(|t| t.status.clone());
        let activated_at = telco
            .and_then(|t| {
                t.activation_date
                    .as_deref()
                    .or(t.initial_activation_date.as_deref())
            })
            .and_then(|s| s.get(..10))
            .map(ToString::to_string);
        let referral = telco
            .and_then(|t| t.billing_info.as_ref())
            .and_then(|b| b.referral_code.clone());

        self.db.save_account_cache(
            account_id,
            msisdn.as_deref(),
            email.as_deref(),
            full_name.as_deref(),
            plan_name.as_deref(),
            sin.as_deref(),
            status.as_deref(),
            activated_at.as_deref(),
            referral.as_deref(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )?;
        Ok(())
    }

    // ---- Refresh & Data Fetching ----------------------------------------

    async fn call_with_token_refresh<T, F>(
        &self,
        account_id: &str,
        client: &Arc<PovoClient>,
        op: F,
    ) -> Result<T, ServiceError>
    where
        T: Send + 'static,
        F: Fn(&PovoClient) -> Result<T, PovoError> + Send + Sync + Clone + 'static,
    {
        // Refresh only once expired (povo returns the same JWT when called early).
        let now_sec = Utc::now().timestamp();
        let should_refresh = {
            let c = client.clone();
            tokio::task::spawn_blocking(move || {
                should_refresh_token(c.expires_at(), c.auth_token().is_some(), now_sec)
            })
            .await?
        };

        if should_refresh {
            self.try_refresh_token(account_id, client).await?;
        }

        let c1 = client.clone();
        let op1 = op.clone();
        let res = tokio::task::spawn_blocking(move || op1(&c1)).await?;
        match res {
            Ok(val) => Ok(val),
            Err(PovoError::Api { status: 401, .. }) => {
                self.try_refresh_token(account_id, client).await?;
                let c2 = client.clone();
                let op2 = op;
                match tokio::task::spawn_blocking(move || op2(&c2)).await? {
                    Ok(v) => Ok(v),
                    Err(e) => {
                        if matches!(e, PovoError::Api { status: 401, .. } | PovoError::Unauthenticated) {
                            let _ = self.db.set_needs_relogin(account_id, true);
                        }
                        Err(ServiceError::Povo(e))
                    }
                }
            }
            Err(PovoError::Unauthenticated) => {
                let _ = self.db.set_needs_relogin(account_id, true);
                Err(ServiceError::Povo(PovoError::Unauthenticated))
            }
            Err(e) => Err(ServiceError::Povo(e)),
        }
    }

    async fn try_refresh_token(
        &self,
        account_id: &str,
        client: &Arc<PovoClient>,
    ) -> Result<(), ServiceError> {
        // Refuse to write back a refreshed token if the account's persisted device_id changed.
        let expected_device = self
            .db
            .get_account_secret(account_id)?
            .map(|s| s.device_id);
        let client_device = {
            let c = client.clone();
            tokio::task::spawn_blocking(move || c.device_id()).await?
        };
        if expected_device.as_deref() != Some(client_device.as_str()) {
            return Err(ServiceError::Povo(PovoError::Unauthenticated));
        }

        let c = client.clone();
        match tokio::task::spawn_blocking(move || c.refresh_token()).await? {
            Ok(tok) => {
                self.update_rotated_token(account_id, &tok.auth_token)?;
                Ok(())
            }
            Err(e) => {
                if matches!(
                    e,
                    PovoError::Api {
                        status: 401 | 403,
                        ..
                    } | PovoError::Unauthenticated
                ) {
                    let _ = self.db.set_needs_relogin(account_id, true);
                }
                Err(ServiceError::Povo(e))
            }
        }
    }

    pub async fn refresh_account(
        &self,
        account_id: &str,
        force_bills: bool,
    ) -> Result<AccountSummary, ServiceError> {
        let _permit = self.refresh_semaphore.acquire().await.unwrap();
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;

        let client = self.client_for_account(account_id)?;
        let prev = self.db.get_account(account_id)?;
        let now_ms = Utc::now().timestamp_millis();

        let profile_res = self
            .call_with_token_refresh(account_id, &client, |c| c.get_profile())
            .await;

        let profile = match profile_res {
            Ok(p) => p,
            Err(e) => {
                let msg = e.to_string();
                let _ = self.db.set_account_error(account_id, Some(&msg));
                return Err(e);
            }
        };

        let telco = profile.telco_info.as_ref();
        let msisdn = telco.and_then(|t| t.phone_no.clone());
        let email = profile
            .email
            .clone()
            .or_else(|| telco.and_then(|t| t.service_account_email.clone()));
        let full_name = telco
            .and_then(|t| t.customer_name.clone())
            .or_else(|| profile.first_name.clone());
        let plan_name = telco
            .and_then(|t| t.billing_info.as_ref())
            .and_then(|b| b.plan_name.clone());
        let sin = telco.and_then(|t| t.service_instance_no.clone());
        let status = telco.and_then(|t| t.status.clone());
        let activated_at = telco
            .and_then(|t| {
                t.activation_date
                    .as_deref()
                    .or(t.initial_activation_date.as_deref())
            })
            .and_then(|s| s.get(..10))
            .map(ToString::to_string);
        let mut referral_code = telco
            .and_then(|t| t.billing_info.as_ref())
            .and_then(|b| b.referral_code.clone());

        if let Some(ref s) = sin {
            if let Ok(Some(mut secret)) = self.db.get_account_secret(account_id) {
                if secret.sin.as_deref() != Some(s.as_str()) {
                    secret.sin = Some(s.clone());
                    let _ = self
                        .db
                        .upsert_account_secret(account_id, None, &secret, false);
                }
            }
        }

        // Fetch usage
        let usage: Option<PlanUsage> = match self
            .call_with_token_refresh(account_id, &client, |c| c.get_plan_usage_json())
            .await
        {
            Ok(raw) => parsers::parse_plan_usage(&raw),
            Err(_) => None,
        };

        // Fetch referral code if absent
        if referral_code.is_none() {
            if let Ok(raw) = self
                .call_with_token_refresh(account_id, &client, |c| c.get_referral_code_json())
                .await
            {
                referral_code = parsers::parse_referral_code(&raw);
            }
        }

        // Fetch active toppings (non-localized Quilt page)
        let active_toppings: Option<Vec<ActiveTopping>> = match self
            .call_with_token_refresh(account_id, &client, |c| {
                c.get_quilt_page_json("user-plan-details-v2".to_string())
            })
            .await
        {
            Ok(raw) => Some(parsers::parse_active_toppings(&raw)),
            Err(_) => None,
        };

        // Fetch profile web info (payment masked + web pages)
        let profile_web: Option<ProfileWebInfo> = match self
            .call_with_token_refresh(account_id, &client, |c| {
                c.get_quilt_page_json("profile".to_string())
            })
            .await
        {
            Ok(raw) => Some(parsers::parse_profile_web(&raw)),
            Err(_) => None,
        };

        // Bills & purchase history are throttled (~55-60 mins) during background refreshes.
        let last_bills_at = prev.as_ref().and_then(|p| p.last_bills_refreshed_at);
        let should_fetch_bills = force_bills
            || last_bills_at
                .map(|ts| now_ms - ts >= BILLS_THROTTLE_MS)
                .unwrap_or(true);

        let mut bills: Option<BillsDocument> = None;
        let mut purchases: Option<Vec<PurchaseRecord>> = None;
        let mut new_bills_ts: Option<i64> = None;

        if should_fetch_bills {
            if let Ok(raw) = self
                .call_with_token_refresh(account_id, &client, |c| {
                    c.get_json(
                        "layout/bills/info".to_string(),
                        None,
                        "v5".to_string(),
                        "ja".to_string(),
                    )
                })
                .await
            {
                bills = parsers::parse_bills_document(&raw);
            }

            if let Ok(raw) = self
                .call_with_token_refresh(account_id, &client, |c| {
                    c.get_quilt_page_json("order-history".to_string())
                })
                .await
            {
                purchases = Some(parsers::parse_purchases(&raw));
            }

            if bills.is_some() || purchases.is_some() {
                new_bills_ts = Some(now_ms);
            }
        }

        self.db.save_account_cache(
            account_id,
            msisdn.as_deref(),
            email.as_deref(),
            full_name.as_deref(),
            plan_name.as_deref(),
            sin.as_deref(),
            status.as_deref(),
            activated_at.as_deref(),
            referral_code.as_deref(),
            usage.as_ref(),
            active_toppings.as_deref(),
            purchases.as_deref(),
            bills.as_ref(),
            profile_web.as_ref(),
            Some(now_ms),
            new_bills_ts,
            None,
        )?;
        self.db.set_needs_relogin(account_id, false)?;

        self.db
            .get_account(account_id)?
            .ok_or_else(|| ServiceError::NotFound(account_id.to_string()))
    }

    pub async fn refresh_all(
        self: &Arc<Self>,
        force_bills: bool,
    ) -> Vec<(String, Result<AccountSummary, String>)> {
        let ids = match self.db.list_account_ids() {
            Ok(ids) => ids,
            Err(_) => return Vec::new(),
        };
        let mut set = tokio::task::JoinSet::new();
        for id in ids {
            let svc = Arc::clone(self);
            set.spawn(async move {
                let res = svc
                    .refresh_account(&id, force_bills)
                    .await
                    .map_err(|e| e.to_string());
                (id, res)
            });
        }
        let mut results = Vec::new();
        while let Some(joined) = set.join_next().await {
            if let Ok(item) = joined {
                results.push(item);
            }
        }
        results
    }

    // ---- Catalogue, Purchase, PDF ---------------------------------------

    pub async fn fetch_topping_catalogue(
        &self,
        account_id: &str,
    ) -> Result<Vec<ToppingSection>, ServiceError> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;
        let client = self.client_for_account(account_id)?;
        let raw = self
            .call_with_token_refresh(account_id, &client, |c| {
                c.get_quilt_page_json("dashboard-v2".to_string())
            })
            .await?;
        Ok(parsers::parse_catalogue(&raw))
    }

    pub async fn place_topping_order(
        &self,
        account_id: &str,
        sku: &str,
        redirect_url: &str,
    ) -> Result<ToppingOrderResult, ServiceError> {
        {
            let mut inflight = self.in_flight_orders.lock().unwrap();
            if !inflight.insert(account_id.to_string()) {
                return Err(ServiceError::OrderInFlight);
            }
        }
        let result = self
            .place_topping_order_inner(account_id, sku, redirect_url)
            .await;
        self.in_flight_orders.lock().unwrap().remove(account_id);
        result
    }

    async fn place_topping_order_inner(
        &self,
        account_id: &str,
        sku: &str,
        redirect_url: &str,
    ) -> Result<ToppingOrderResult, ServiceError> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;
        let client = self.client_for_account(account_id)?;
        let sku_owned = sku.to_string();
        let redir_owned = redirect_url.to_string();

        // Never auto-retry order submission on transport failure.
        let order = self
            .call_with_token_refresh(account_id, &client, move |c| {
                c.place_topping_order(sku_owned.clone(), Some(redir_owned.clone()))
            })
            .await?;

        Ok(ToppingOrderResult {
            challenge_url: order.challenge_url,
            order_ref: order.order_ref.or(order.order_id),
            payment_ref: order.p_ref,
        })
    }

    pub async fn verify_order_in_history(
        &self,
        account_id: &str,
        order_ref: Option<&str>,
    ) -> Result<PurchaseExecutionResult, ServiceError> {
        let summary = self.refresh_account(account_id, true).await?;
        let matched = order_ref.and_then(|ord_ref| {
            summary.purchases.iter().find(|p| {
                p.order_id.as_deref() == Some(ord_ref) && p.succeeded
            })
        });

        let (verified, message) = if let Some(m) = matched {
            let title = m
                .products
                .first()
                .and_then(|p| p.name.as_deref())
                .unwrap_or("トッピング");
            (Some(true), format!("購入確認済み: {}", title))
        } else {
            (
                Some(false),
                "注文履歴との照合が未確認です。時間をおいて再更新するか履歴を確認してください。"
                    .to_string(),
            )
        };

        Ok(PurchaseExecutionResult {
            order: ToppingOrderResult {
                challenge_url: None,
                order_ref: order_ref.map(ToString::to_string),
                payment_ref: None,
            },
            opened_3ds: true,
            verified,
            message,
        })
    }

    pub async fn download_bill_pdf(
        &self,
        account_id: &str,
        bill_id: &str,
    ) -> Result<Vec<u8>, ServiceError> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;
        let client = self.client_for_account(account_id)?;
        let bid = bill_id.to_string();
        let bytes = self
            .call_with_token_refresh(account_id, &client, move |c| {
                c.download_bill_pdf(bid.clone())
            })
            .await?;
        Ok(bytes)
    }

    /// Raw JSON fallback for diagnostics (optional developer inspection).
    pub async fn raw_get(&self, account_id: &str, path: &str) -> Result<Value, ServiceError> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;
        let client = self.client_for_account(account_id)?;
        let p = path.to_string();
        let raw = self
            .call_with_token_refresh(account_id, &client, move |c| {
                if p.starts_with('/') {
                    c.get_raw_json(p.clone())
                } else {
                    c.get_json(p.clone(), None, "v4".to_string(), "ja".to_string())
                }
            })
            .await?;
        Ok(serde_json::from_str(&raw).unwrap_or(Value::String(raw)))
    }
}

pub fn should_refresh_token(expires_at: Option<i64>, has_token: bool, now_sec: i64) -> bool {
    if !has_token {
        return false;
    }
    match expires_at {
        Some(exp) => exp <= now_sec,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_refresh_boundary_matches_jwt_expiry() {
        let now = 1_700_000_000;
        assert!(!should_refresh_token(Some(now + 1), true, now));
        assert!(should_refresh_token(Some(now), true, now));
        assert!(should_refresh_token(Some(now - 60), true, now));
        assert!(should_refresh_token(None, true, now));
        assert!(!should_refresh_token(None, false, now));
    }
}
