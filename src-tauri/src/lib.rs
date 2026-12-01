mod db;
mod dpapi;
mod exporter;
mod models;
mod parsers;
mod povo_service;
mod scheduler;
mod tray;
mod updater;
mod webview;

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_opener::OpenerExt;

use crate::db::Database;
use crate::models::{
    expiry_from_purchase_date, AccountSummary, AppSettings, LoginCompleteResult,
    LoginWizardStartResult, OtpSentResult, PurchaseExecutionResult, ReleaseCheckResult,
    ToppingOrderResult, ToppingSection,
};
use crate::povo_service::PovoService;

pub struct AppState {
    pub service: Arc<PovoService>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshItemResult {
    pub account_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[tauri::command]
async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountSummary>, String> {
    state.service.db.list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
async fn refresh_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    force_bills: bool,
) -> Result<AccountSummary, String> {
    let res = state
        .service
        .refresh_account(&account_id, force_bills)
        .await
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(res)
}

#[tauri::command]
async fn refresh_all_accounts(
    app: AppHandle,
    state: State<'_, AppState>,
    force_bills: bool,
) -> Result<Vec<RefreshItemResult>, String> {
    let raw = state.service.refresh_all(force_bills).await;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(raw
        .into_iter()
        .map(|(account_id, res)| match res {
            Ok(_) => RefreshItemResult {
                account_id,
                ok: true,
                error: None,
            },
            Err(e) => RefreshItemResult {
                account_id,
                ok: false,
                error: Some(e),
            },
        })
        .collect())
}

#[tauri::command]
async fn login_start(
    state: State<'_, AppState>,
    email: Option<String>,
    phone_no: Option<String>,
    existing_account_id: Option<String>,
) -> Result<LoginWizardStartResult, String> {
    state
        .service
        .login_start(email, phone_no, existing_account_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn login_send_otp(
    state: State<'_, AppState>,
    wizard_id: String,
    channel: String,
) -> Result<OtpSentResult, String> {
    state
        .service
        .login_send_otp(wizard_id, channel)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn login_submit(
    app: AppHandle,
    state: State<'_, AppState>,
    wizard_id: String,
    email_auth_id: Option<String>,
    email_otp: Option<String>,
    mobile_auth_id: Option<String>,
    mobile_otp: Option<String>,
) -> Result<LoginCompleteResult, String> {
    let res = state
        .service
        .login_submit(wizard_id, email_auth_id, email_otp, mobile_auth_id, mobile_otp)
        .await
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(res)
}

#[tauri::command]
async fn login_submit_pin(
    app: AppHandle,
    state: State<'_, AppState>,
    wizard_id: String,
    pin: String,
) -> Result<LoginCompleteResult, String> {
    let res = state
        .service
        .login_submit_pin(wizard_id, pin)
        .await
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(res)
}

#[tauri::command]
async fn set_account_nickname(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    nickname: Option<String>,
) -> Result<(), String> {
    state
        .service
        .db
        .set_account_nickname(&account_id, nickname.as_deref())
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(())
}

#[tauri::command]
async fn delete_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    state.service.invalidate_client(&account_id);
    state
        .service
        .db
        .delete_account(&account_id)
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(())
}

#[tauri::command]
async fn set_suspension_rule(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    expiry_date: Option<String>,
    purchase_date: Option<String>,
    duration_days: Option<i64>,
) -> Result<(), String> {
    let final_expiry = if let Some(exp) = expiry_date.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        chrono::NaiveDate::parse_from_str(&exp, "%Y-%m-%d")
            .map_err(|_| "有効期限は YYYY-MM-DD 形式で入力してください".to_string())?;
        exp
    } else if let (Some(p_date), Some(days)) = (purchase_date, duration_days) {
        expiry_from_purchase_date(&p_date, days)
            .ok_or_else(|| "購入日または有効日数（1以上）が不正です".to_string())?
    } else {
        return Err("有効期限、または購入日＋有効日数を入力してください".into());
    };

    state
        .service
        .db
        .set_suspension_rule(&account_id, &final_expiry)
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(())
}

#[tauri::command]
async fn clear_suspension_rule(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    state
        .service
        .db
        .clear_suspension_rule(&account_id)
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(())
}

#[tauri::command]
async fn fetch_topping_catalogue(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<Vec<ToppingSection>, String> {
    state
        .service
        .fetch_topping_catalogue(&account_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn purchase_topping(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    sku: String,
) -> Result<PurchaseExecutionResult, String> {
    const REDIRECT_URL: &str = "https://povo.jp/success";
    let order: ToppingOrderResult = state
        .service
        .place_topping_order(&account_id, &sku, REDIRECT_URL)
        .await
        .map_err(|e| e.to_string())?;

    if let Some(ref challenge_url) = order.challenge_url {
        webview::open_3ds_webview(
            &app,
            account_id,
            challenge_url.clone(),
            REDIRECT_URL.to_string(),
            order.order_ref.clone(),
        )?;
        Ok(PurchaseExecutionResult {
            order,
            opened_3ds: true,
            verified: None,
            message: "3-D Secure 本人認証画面を開きました。認証完了まで課金されません。".into(),
        })
    } else {
        let check = state
            .service
            .verify_order_in_history(&account_id, order.order_ref.as_deref())
            .await
            .map_err(|e| e.to_string())?;
        tray::refresh_tray_menu(&app, &state.service);
        let _ = app.emit("povo://accounts-updated", ());
        Ok(PurchaseExecutionResult {
            order,
            opened_3ds: false,
            verified: check.verified,
            message: check.message,
        })
    }
}

#[tauri::command]
async fn verify_3ds_purchase(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    order_ref: Option<String>,
) -> Result<PurchaseExecutionResult, String> {
    let res = state
        .service
        .verify_order_in_history(&account_id, order_ref.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app, &state.service);
    let _ = app.emit("povo://accounts-updated", ());
    Ok(res)
}

#[tauri::command]
async fn download_and_open_bill_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    bill_id: String,
    save_path: Option<String>,
) -> Result<String, String> {
    let bytes = state
        .service
        .download_bill_pdf(&account_id, &bill_id)
        .await
        .map_err(|e| e.to_string())?;

    let target_path: PathBuf = if let Some(path) = save_path {
        PathBuf::from(path)
    } else {
        let dir = std::env::temp_dir().join("povo-windows-bills");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let safe_id: String = bill_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        dir.join(format!("povo-bill-{}.pdf", safe_id))
    };

    std::fs::write(&target_path, bytes).map_err(|e| e.to_string())?;
    let path_str = target_path.to_string_lossy().to_string();
    app.opener()
        .open_path(&path_str, None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path_str)
}

#[tauri::command]
async fn open_official_web_page(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    title: String,
    link: String,
    exit_url: Option<String>,
    needs_xauth: bool,
) -> Result<(), String> {
    if needs_xauth {
        let _ = state.service.ensure_fresh_token(&account_id).await;
    }
    webview::open_official_webview(
        &app,
        &state.service,
        account_id,
        title,
        link,
        exit_url,
        needs_xauth,
    )
}

#[tauri::command]
async fn open_povo_ai(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    let _ = state.service.ensure_fresh_token(&account_id).await;
    webview::open_feature_webview(&app, &state.service, account_id, webview::FeatureWebApp::PovoAi)
}

#[tauri::command]
async fn open_atelier_povo(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    let _ = state.service.ensure_fresh_token(&account_id).await;
    webview::open_feature_webview(
        &app,
        &state.service,
        account_id,
        webview::FeatureWebApp::AtelierPovo,
    )
}

fn apply_ui_scale(app: &AppHandle, scale: f64) -> f64 {
    let clamped = (scale.clamp(0.7, 1.5) * 100.0).round() / 100.0;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_zoom(clamped);
    }
    clamped
}

#[tauri::command]
async fn set_ui_scale(
    app: AppHandle,
    state: State<'_, AppState>,
    scale: f64,
) -> Result<f64, String> {
    let clamped = apply_ui_scale(&app, scale);
    let mut settings = state.service.db.get_settings().map_err(|e| e.to_string())?;
    settings.ui_scale = clamped;
    state
        .service
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(clamped)
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.service.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<(), String> {
    settings.ui_scale = apply_ui_scale(&app, settings.ui_scale);
    state
        .service
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;

    let autostart = app.autolaunch();
    if settings.autostart {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }
    Ok(())
}

#[tauri::command]
async fn export_accounts_file(
    state: State<'_, AppState>,
    format: String,
    destination_path: String,
) -> Result<String, String> {
    let accounts = state
        .service
        .db
        .list_accounts()
        .map_err(|e| e.to_string())?;
    let content = match format.to_ascii_lowercase().as_str() {
        "csv" => exporter::export_accounts_csv(&accounts),
        "json" => exporter::export_accounts_json(&accounts).map_err(|e| e.to_string())?,
        _ => return Err("Unsupported export format (use csv or json)".into()),
    };
    std::fs::write(&destination_path, content).map_err(|e| e.to_string())?;
    Ok(destination_path)
}

#[tauri::command]
async fn check_github_updates() -> Result<ReleaseCheckResult, String> {
    tokio::task::spawn_blocking(updater::check_latest_release_blocking)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_and_install_update(app: AppHandle) -> Result<(), String> {
    tokio::task::spawn_blocking(move || updater::download_and_apply_update(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only http/https URLs are supported".into());
    }
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn raw_api_get(
    state: State<'_, AppState>,
    account_id: String,
    path: String,
) -> Result<serde_json::Value, String> {
    state
        .service
        .raw_get(&account_id, &path)
        .await
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db = Arc::new(Database::open_default().expect("failed to initialize local SQLite database"));
    let service = Arc::new(PovoService::new(db));
    let tray_service = service.clone();
    let scheduler_service = service.clone();
    let close_service = service.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { service })
        .setup(move |app| {
            let initial_scale = tray_service
                .db
                .get_settings()
                .map(|s| s.ui_scale)
                .unwrap_or(1.0);
            apply_ui_scale(app.handle(), initial_scale);
            tray::setup_tray(app.handle(), tray_service.clone())?;
            scheduler::start_background_scheduler(app.handle().clone(), scheduler_service.clone());
            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let minimize = close_service
                        .db
                        .get_settings()
                        .map(|s| s.minimize_to_tray)
                        .unwrap_or(true);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_accounts,
            refresh_account,
            refresh_all_accounts,
            login_start,
            login_send_otp,
            login_submit,
            login_submit_pin,
            set_account_nickname,
            delete_account,
            set_suspension_rule,
            clear_suspension_rule,
            fetch_topping_catalogue,
            purchase_topping,
            verify_3ds_purchase,
            download_and_open_bill_pdf,
            open_official_web_page,
            open_povo_ai,
            open_atelier_povo,
            set_ui_scale,
            get_settings,
            save_settings,
            export_accounts_file,
            check_github_updates,
            download_and_install_update,
            open_external_url,
            raw_api_get,
        ])
        .run(tauri::generate_context!())
        .expect("error while running povo-windows");
}
