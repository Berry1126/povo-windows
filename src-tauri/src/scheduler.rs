use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

use crate::models::{format_kb, AccountSummary, AppSettings};
use crate::povo_service::PovoService;
use crate::tray::refresh_tray_menu;

pub fn start_background_scheduler(app: AppHandle, service: Arc<PovoService>) {
    tauri::async_runtime::spawn(async move {
        // Short initial delay before first background tick so startup feels instant.
        tokio::time::sleep(Duration::from_secs(20)).await;

        loop {
            let settings = service.db.get_settings().unwrap_or_default();
            let interval_mins = settings.refresh_interval_minutes.max(5) as u64;

            if settings.auto_refresh_enabled {
                let results = service.refresh_all(false).await;
                refresh_tray_menu(&app, &service);
                let _ = app.emit("povo://accounts-updated", ());

                if let Ok(accounts) = service.db.list_accounts() {
                    evaluate_notifications(&app, &service, &settings, &accounts, &results);
                }
            }

            tokio::time::sleep(Duration::from_secs(interval_mins * 60)).await;
        }
    });
}

fn send_toast(app: &AppHandle, title: &str, body: &str) -> bool {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .is_ok()
}

fn account_display_name(acc: &AccountSummary) -> String {
    acc.nickname
        .clone()
        .or_else(|| acc.msisdn.clone())
        .or_else(|| acc.email.clone())
        .unwrap_or_else(|| "povo回線".to_string())
}

fn evaluate_notifications(
    app: &AppHandle,
    service: &PovoService,
    settings: &AppSettings,
    accounts: &[AccountSummary],
    results: &[(String, Result<AccountSummary, String>)],
) {
    let today_str = chrono::Local::now().format("%Y-%m-%d").to_string();

    for acc in accounts {
        let label = account_display_name(acc);

        // 1. 180-day suspension rule alert (deduplicated per suspends_on date)
        if settings.notify_suspension {
            if let (Some(rule), Some(forecast)) =
                (&acc.suspension_rule, &acc.suspension_forecast)
            {
                if forecast.days_left <= settings.suspension_alert_days
                    && rule.notified_for.as_deref() != Some(forecast.suspends_on.as_str())
                {
                    let msg = if forecast.overdue {
                        format!(
                            "{}: 利用停止予定日（{}）を {} 日過ぎています。有料トッピング購入をご検討ください。",
                            label,
                            forecast.suspends_on,
                            forecast.days_left.abs()
                        )
                    } else {
                        format!(
                            "{}: 利用停止予定日（{}）まで残り {} 日です。",
                            label, forecast.suspends_on, forecast.days_left
                        )
                    };
                    if send_toast(app, "povo 180日ルール警告", &msg) {
                        let _ = service
                            .db
                            .mark_suspension_notified(&acc.id, &forecast.suspends_on);
                    }
                }
            }
        }

        // 2. Low data alert (deduplicated per day + reset when usage recovers)
        if settings.notify_low_data {
            if let Some(ref usage) = acc.usage {
                let threshold_kb = settings.low_data_threshold_mb * 1024.0;
                let dedup_key = format!("low_data:{}", acc.id);
                if usage.total_left_kb <= threshold_kb {
                    let already = service
                        .db
                        .get_notification_dedup(&dedup_key)
                        .ok()
                        .flatten();
                    if already.as_deref() != Some(today_str.as_str()) {
                        let msg = format!(
                            "{}: データ残量が {} です。",
                            label,
                            format_kb(usage.total_left_kb)
                        );
                        if send_toast(app, "povo データ残量低下", &msg) {
                            let _ = service.db.set_notification_dedup(&dedup_key, &today_str);
                        }
                    }
                } else {
                    let _ = service.db.set_notification_dedup(&dedup_key, "");
                }
            }
        }
    }

    // 3. Refresh error notification (deduplicated per day)
    if settings.notify_refresh_error {
        let failed: Vec<String> = results
            .iter()
            .filter_map(|(id, res)| {
                if res.is_err() {
                    accounts
                        .iter()
                        .find(|a| a.id == *id)
                        .map(account_display_name)
                } else {
                    None
                }
            })
            .collect();
        if !failed.is_empty() {
            let dedup_key = "refresh_error_day";
            let already = service
                .db
                .get_notification_dedup(dedup_key)
                .ok()
                .flatten();
            if already.as_deref() != Some(today_str.as_str()) {
                let msg = format!("更新に失敗した回線: {}", failed.join(", "));
                if send_toast(app, "povo 更新エラー", &msg) {
                    let _ = service.db.set_notification_dedup(dedup_key, &today_str);
                }
            }
        }
    }
}
