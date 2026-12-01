use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataBucketKind {
    Basic,
    Extra,
    Boost,
    Bonus,
    Plus,
}

impl DataBucketKind {
    pub fn json_key(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Extra => "extra",
            Self::Boost => "boost",
            Self::Bonus => "bonus",
            Self::Plus => "plus",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "基本",
            Self::Extra => "追加",
            Self::Boost => "トッピング",
            Self::Bonus => "ボーナス",
            Self::Plus => "プラス",
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::Basic,
            Self::Extra,
            Self::Boost,
            Self::Bonus,
            Self::Plus,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataBucket {
    pub kind: DataBucketKind,
    pub label: String,
    pub used_kb: f64,
    pub left_kb: f64,
    pub plan_kb: Option<f64>,
    pub section: Option<String>,
    pub unit: Option<String>,
    pub section_min_value_kb: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanUsage {
    pub buckets: Vec<DataBucket>,
    pub total_left_kb: f64,
    pub total_used_kb: f64,
    pub promotion_line1: Option<String>,
    pub promotion_line2: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTopping {
    pub section: Option<String>,
    pub name: String,
    pub remaining: Option<String>,
    pub expiry: Option<String>,
    pub expiry_date: Option<String>,
    pub expiry_remaining: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchasedProduct {
    pub name: Option<String>,
    pub price: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseRecord {
    pub order_id: Option<String>,
    pub status: Option<String>,
    pub order_status: Option<String>,
    pub purchase_date: Option<String>,
    pub products: Vec<PurchasedProduct>,
    pub succeeded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyValue {
    pub value: f64,
    pub prefix: Option<String>,
    pub postfix: Option<String>,
    pub discount: Option<f64>,
    pub formatted: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillStatus {
    Paid,
    Unpaid,
    Upcoming,
    Instant,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillItem {
    pub bill_id: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub status: BillStatus,
    pub amount: Option<MoneyValue>,
    pub time_epoch_millis: Option<i64>,
    pub has_pdf: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillsDocument {
    pub past: Vec<BillItem>,
    pub upcoming: Vec<BillItem>,
    pub instant_charges: Vec<BillItem>,
    pub instant_charges_paid: Option<MoneyValue>,
    pub upcoming_total: Option<MoneyValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PovoWebPageKind {
    Email,
    Payment,
    Contract,
}

impl PovoWebPageKind {
    pub fn of_link(link: &str) -> Option<Self> {
        let after_host = if let Some(idx) = link.find("://") {
            let rest = &link[idx + 3..];
            match rest.find('/') {
                Some(slash) => &rest[slash..],
                None => "/",
            }
        } else {
            link
        };
        let path = after_host
            .split('?')
            .next()
            .unwrap_or(after_host)
            .split('#')
            .next()
            .unwrap_or(after_host)
            .trim_end_matches('/');
        match path {
            "/profile/email" => Some(Self::Email),
            "/manage/payment-details" => Some(Self::Payment),
            "/manage/order" => Some(Self::Contract),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PovoWebPage {
    pub kind: PovoWebPageKind,
    pub link: String,
    pub exit_url: Option<String>,
    pub needs_xauth: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileWebInfo {
    pub payment_masked: Option<String>,
    pub web_pages: Vec<PovoWebPage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToppingProduct {
    pub id: String,
    pub name: String,
    pub validity: Option<String>,
    pub price: Option<String>,
    pub requires_3ds: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToppingSection {
    pub title: Option<String>,
    pub products: Vec<ToppingProduct>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToppingOrderResult {
    pub challenge_url: Option<String>,
    pub order_ref: Option<String>,
    pub payment_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspensionRule {
    pub expiry_date: String,
    pub notified_for: Option<String>,
    pub updated_at_epoch_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspensionForecast {
    pub expiry_date: String,
    pub suspends_on: String,
    pub terminates_on: String,
    pub days_left: i64,
    pub overdue: bool,
}

pub const SUSPENSION_WINDOW_DAYS: i64 = 180;
pub const TERMINATION_GRACE_DAYS: i64 = 30;

pub fn calculate_suspension_forecast(
    expiry_date: &str,
    today: NaiveDate,
) -> Option<SuspensionForecast> {
    let expiry = NaiveDate::parse_from_str(expiry_date.trim(), "%Y-%m-%d").ok()?;
    // Count starts the day after expiry ("翌日から180日間"), so suspension starts on expiry + 181.
    let suspends_on = expiry + chrono::Duration::days(SUSPENSION_WINDOW_DAYS + 1);
    let terminates_on = suspends_on + chrono::Duration::days(TERMINATION_GRACE_DAYS);
    let days_left = (suspends_on - today).num_days();
    Some(SuspensionForecast {
        expiry_date: expiry.format("%Y-%m-%d").to_string(),
        suspends_on: suspends_on.format("%Y-%m-%d").to_string(),
        terminates_on: terminates_on.format("%Y-%m-%d").to_string(),
        days_left,
        overdue: days_left < 0,
    })
}

pub fn expiry_from_purchase_date(purchase_date: &str, duration_days: i64) -> Option<String> {
    if duration_days < 1 {
        return None;
    }
    let purchase = NaiveDate::parse_from_str(purchase_date.trim(), "%Y-%m-%d").ok()?;
    Some((purchase + chrono::Duration::days(duration_days)).format("%Y-%m-%d").to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: String,
    pub nickname: Option<String>,
    pub msisdn: Option<String>,
    pub email: Option<String>,
    pub full_name: Option<String>,
    pub plan_name: Option<String>,
    pub sin: Option<String>,
    pub account_status: Option<String>,
    pub activated_at: Option<String>,
    pub referral_code: Option<String>,
    pub needs_relogin: bool,
    pub last_refreshed_at: Option<i64>,
    pub last_bills_refreshed_at: Option<i64>,
    pub last_error: Option<String>,
    pub usage: Option<PlanUsage>,
    pub active_toppings: Vec<ActiveTopping>,
    pub purchases: Vec<PurchaseRecord>,
    pub bills: Option<BillsDocument>,
    pub profile_web: Option<ProfileWebInfo>,
    pub suspension_rule: Option<SuspensionRule>,
    pub suspension_forecast: Option<SuspensionForecast>,
}

/// DPAPI-protected account credentials stored separately from API cache.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSecretPayload {
    pub auth_token: Option<String>,
    pub device_id: String,
    pub sin: Option<String>,
    pub pin_token: Option<String>,
    pub identifier: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
    Povo,
}

fn default_ui_scale() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemeMode,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f64,
    pub minimize_to_tray: bool,
    pub autostart: bool,
    pub auto_refresh_enabled: bool,
    pub refresh_interval_minutes: u32,
    pub notify_suspension: bool,
    pub suspension_alert_days: i64,
    pub notify_low_data: bool,
    pub low_data_threshold_mb: f64,
    pub notify_refresh_error: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            ui_scale: 1.0,
            minimize_to_tray: true,
            autostart: false,
            auto_refresh_enabled: true,
            refresh_interval_minutes: 15,
            notify_suspension: true,
            suspension_alert_days: 14,
            notify_low_data: true,
            low_data_threshold_mb: 512.0,
            notify_refresh_error: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginWizardStartResult {
    pub wizard_id: String,
    pub required_actions: Vec<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpSentResult {
    pub auth_id: String,
    pub channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginCompleteResult {
    pub account_id: String,
    pub requires_pin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub notes: Option<String>,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub sha256_url: Option<String>,
    pub install_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseExecutionResult {
    pub order: ToppingOrderResult,
    pub opened_3ds: bool,
    pub verified: Option<bool>,
    pub message: String,
}

pub fn format_kb(kb: f64) -> String {
    if kb >= 1024.0 * 1024.0 {
        format!("{:.2} GB", kb / (1024.0 * 1024.0))
    } else if kb >= 1024.0 {
        format!("{:.1} MB", kb / 1024.0)
    } else {
        format!("{:.0} KB", kb)
    }
}
