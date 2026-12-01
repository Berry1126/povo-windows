use std::sync::Arc;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

use crate::models::format_kb;
use crate::povo_service::PovoService;

const TRAY_ID: &str = "povo-tray";

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn build_tray_menu(
    app: &AppHandle,
    service: &PovoService,
) -> Result<Menu<tauri::Wry>, tauri::Error> {
    let show_item = MenuItem::with_id(app, "show", "ウィンドウを表示", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh_all", "すべて更新", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;

    let mut items: Vec<Box<dyn tauri::menu::IsMenuItem<tauri::Wry>>> = vec![
        Box::new(show_item),
        Box::new(refresh_item),
        Box::new(sep1),
    ];

    if let Ok(accounts) = service.db.list_accounts() {
        if accounts.is_empty() {
            let empty = MenuItem::with_id(
                app,
                "account_empty",
                "アカウント未登録",
                false,
                None::<&str>,
            )?;
            items.push(Box::new(empty));
        } else {
            for acc in accounts.iter().take(12) {
                let name = acc
                    .nickname
                    .as_deref()
                    .or(acc.msisdn.as_deref())
                    .or(acc.email.as_deref())
                    .unwrap_or("povo回線");
                let left = acc
                    .usage
                    .as_ref()
                    .map(|u| format_kb(u.total_left_kb))
                    .unwrap_or_else(|| "未取得".to_string());
                let sus = acc
                    .suspension_forecast
                    .as_ref()
                    .map(|f| format!(" · 停止まで{}日", f.days_left))
                    .unwrap_or_default();
                let label = format!("{} : {}{}", name, left, sus);
                let item = MenuItem::with_id(
                    app,
                    format!("acc:{}", acc.id),
                    label,
                    true,
                    None::<&str>,
                )?;
                items.push(Box::new(item));
            }
        }
    }

    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?;
    items.push(Box::new(sep2));
    items.push(Box::new(quit_item));

    let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        items.iter().map(|b| b.as_ref()).collect();
    Menu::with_items(app, &refs)
}

pub fn refresh_tray_menu(app: &AppHandle, service: &PovoService) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, service) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

pub fn setup_tray(app: &AppHandle, service: Arc<PovoService>) -> Result<(), tauri::Error> {
    let menu = build_tray_menu(app, &service)?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default icon".into()))?;

    let svc_menu = service.clone();
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("povo マネージャー")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| {
            let id = event.id.as_ref();
            if id == "show" {
                show_main_window(app);
            } else if id == "quit" {
                app.exit(0);
            } else if id == "refresh_all" {
                let app_c = app.clone();
                let svc_c = svc_menu.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = svc_c.refresh_all(false).await;
                    refresh_tray_menu(&app_c, &svc_c);
                    let _ = app_c.emit("povo://accounts-updated", ());
                });
            } else if let Some(acc_id) = id.strip_prefix("acc:") {
                show_main_window(app);
                let _ = app.emit("povo://select-account", acc_id.to_string());
            }
        })
        .build(app)?;

    Ok(())
}
