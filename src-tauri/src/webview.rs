use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{webview::Cookie, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::povo_service::{PovoService, APP_VERSION};

pub const POVO_AI_URL: &str = "https://aistore.circles.life/ai-chatbox?tenant=povo";
pub const POVO_AI_COOKIE_DOMAIN: &str = ".circles.life";
pub const ATELIER_POVO_URL: &str = "https://explore.povo-innov.net";
pub const ATELIER_POVO_COOKIE_DOMAIN: &str = ".povo-innov.net";
pub const FEATURE_APP_VERSION: &str = "1.72.0-JP";
pub const MOBILE_WEBVIEW_UA: &str = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Mobile Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureWebApp {
    PovoAi,
    AtelierPovo,
}

impl FeatureWebApp {
    pub fn title(self) -> &'static str {
        match self {
            Self::PovoAi => "povo AI",
            Self::AtelierPovo => "アトリエpovo",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::PovoAi => POVO_AI_URL,
            Self::AtelierPovo => ATELIER_POVO_URL,
        }
    }

    pub fn cookie_domain(self) -> &'static str {
        match self {
            Self::PovoAi => POVO_AI_COOKIE_DOMAIN,
            Self::AtelierPovo => ATELIER_POVO_COOKIE_DOMAIN,
        }
    }

    pub fn bridge_name(self) -> &'static str {
        match self {
            Self::PovoAi => "AndroidShareHandlerV1",
            Self::AtelierPovo => "POVO_ANDROID_WEB_BRIDGE",
        }
    }

    pub fn label_prefix(self) -> &'static str {
        match self {
            Self::PovoAi => "povo-ai",
            Self::AtelierPovo => "povo-atelier",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreeDsCompleteEvent {
    pub account_id: String,
    pub order_ref: Option<String>,
    pub matched_redirect: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialWebClosedEvent {
    pub account_id: String,
    pub completed: bool,
}

pub fn is_povo_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    parsed
        .host_str()
        .map(is_povo_host)
        .unwrap_or(false)
}

pub fn is_povo_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "povo.jp" || h.ends_with(".povo.jp")
}

pub fn build_official_web_url(
    base: &str,
    auth_token: Option<&str>,
    device_id: Option<&str>,
    exit_path: Option<&str>,
    needs_xauth: bool,
) -> String {
    if !is_povo_url(base) {
        return base.to_string();
    }
    let Ok(mut parsed) = Url::parse(base) else {
        return base.to_string();
    };

    let existing_keys: std::collections::HashSet<String> =
        parsed.query_pairs().map(|(k, _)| k.into_owned()).collect();

    let mut pairs_to_add: Vec<(String, String)> = Vec::new();
    let mut push_missing = |name: &str, value: &str| {
        if !existing_keys.contains(name) {
            pairs_to_add.push((name.to_string(), value.to_string()));
        }
    };

    if needs_xauth {
        let Some(token) = auth_token.map(str::trim).filter(|s| !s.is_empty()) else {
            return base.to_string();
        };
        let Some(device) = device_id.map(str::trim).filter(|s| !s.is_empty()) else {
            return base.to_string();
        };
        push_missing("device_id", device);
        push_missing("auth_token", token);
        push_missing("webview", "1");
        push_missing("native", "1");
        push_missing("reset", "true");
        push_missing("use_native_ekyc_api", "1");
        push_missing("app_version", APP_VERSION);
    }

    if let Some(exit) = exit_path.map(str::trim).filter(|s| !s.is_empty()) {
        push_missing("return_url", exit);
    }

    if !pairs_to_add.is_empty() {
        let mut qp = parsed.query_pairs_mut();
        for (k, v) in pairs_to_add {
            qp.append_pair(&k, &v);
        }
    }

    parsed.to_string()
}

pub fn extract_rotated_token(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    if !parsed.scheme().eq_ignore_ascii_case("webfront") {
        return None;
    }
    parsed
        .query_pairs()
        .find(|(k, _)| k == "auth_token")
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.trim().is_empty())
}

pub fn convert_browser_scheme(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    if !parsed.scheme().eq_ignore_ascii_case("browser") {
        return None;
    }
    let rest = raw.split_once(':')?.1;
    if rest.is_empty() {
        None
    } else {
        Some(format!("https:{}", rest))
    }
}

fn matches_exit_url(url: &Url, exit_url: Option<&str>) -> bool {
    let Some(exit) = exit_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let clean_exit = exit.trim_end_matches('/');
    let path = url.path().trim_end_matches('/');
    path == clean_exit || path.ends_with(clean_exit)
}

fn matches_redirect_host_and_path(url: &Url, redirect_url: &str) -> bool {
    let Ok(target) = Url::parse(redirect_url) else {
        return false;
    };
    let host_match = url
        .host_str()
        .zip(target.host_str())
        .map(|(a, b)| a.eq_ignore_ascii_case(b))
        .unwrap_or(false);
    let path_match = url.path().trim_end_matches('/') == target.path().trim_end_matches('/');
    host_match && path_match
}

fn build_bridge_init_script(token_opt: Option<&str>) -> String {
    let numeric_version = APP_VERSION.split('-').next().unwrap_or("1.69.0");
    let token_json = token_opt
        .filter(|s| !s.trim().is_empty())
        .map(|t| serde_json::to_string(&serde_json::json!({ "X-Auth": t })).unwrap_or_default())
        .unwrap_or_else(|| "null".to_string());
    let ver_json = serde_json::to_string(&serde_json::json!({ "app_version": numeric_version }))
        .unwrap_or_else(|_| r#"{"app_version":"1.69.0"}"#.to_string());

    format!(
        r#"(function() {{
  if (window.POVO_ANDROID_WEB_BRIDGE) return;
  const _appVer = {ver_json};
  const _tokenPayload = {token_json};
  const _safeCb = /^[A-Za-z_$][A-Za-z0-9_$]{{0,63}}$/;
  function _isPovoOrigin() {{
    const h = (window.location && window.location.hostname || '').toLowerCase();
    return h === 'povo.jp' || h.endsWith('.povo.jp');
  }}
  window.POVO_ANDROID_WEB_BRIDGE = {{
    getAppVersion: function() {{
      return JSON.stringify(_appVer);
    }},
    refreshXAuthToken: function(callbackName, promiseId) {{
      if (!_isPovoOrigin() || !_tokenPayload) return;
      if (typeof callbackName !== 'string' || !_safeCb.test(callbackName)) return;
      const fn = window[callbackName];
      if (typeof fn === 'function') {{
        fn(String(promiseId || ''), JSON.stringify(_tokenPayload));
      }}
    }}
  }};
}})();"#,
        ver_json = ver_json,
        token_json = token_json
    )
}

fn per_account_web_dir(account_id: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let safe_id: String = account_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let dir = base.join("povo-windows").join("web-profiles").join(safe_id);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn open_official_webview(
    app: &AppHandle,
    service: &Arc<PovoService>,
    account_id: String,
    title: String,
    link: String,
    exit_url: Option<String>,
    needs_xauth: bool,
) -> Result<(), String> {
    let secret = service
        .db
        .get_account_secret(&account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Account secret not found".to_string())?;

    let entry_url_str = build_official_web_url(
        &link,
        secret.auth_token.as_deref(),
        Some(secret.device_id.as_str()),
        exit_url.as_deref(),
        needs_xauth,
    );
    let entry_url = Url::parse(&entry_url_str).map_err(|e| e.to_string())?;

    let label = format!(
        "povo-web-{}",
        account_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(12)
            .collect::<String>()
    );
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.close();
    }

    let bridge_token = if needs_xauth {
        secret.auth_token.as_deref()
    } else {
        None
    };
    let init_script = build_bridge_init_script(bridge_token);

    let app_handle = app.clone();
    let service_clone = service.clone();
    let acc_clone = account_id.clone();
    let exit_clone = exit_url.clone();
    let label_clone = label.clone();

    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(entry_url))
        .title(title)
        .inner_size(520.0, 780.0)
        .center()
        .data_directory(per_account_web_dir(&account_id))
        .initialization_script(&init_script)
        .on_navigation(move |nav_url| {
            let url_str = nav_url.as_str();
            if nav_url.scheme().eq_ignore_ascii_case("webfront") {
                if let Some(new_tok) = extract_rotated_token(url_str) {
                    let _ = service_clone.update_rotated_token(&acc_clone, &new_tok);
                }
                return false;
            }
            if let Some(ext_url) = convert_browser_scheme(url_str) {
                let _ = app_handle.opener().open_url(&ext_url, None::<&str>);
                return false;
            }
            if matches!(nav_url.scheme(), "tel" | "mailto" | "sms" | "smsto") {
                let _ = app_handle.opener().open_url(url_str, None::<&str>);
                return false;
            }
            if !matches!(nav_url.scheme(), "http" | "https") {
                return false;
            }
            if matches_exit_url(nav_url, exit_clone.as_deref()) {
                let _ = app_handle.emit(
                    "povo://official-web-closed",
                    OfficialWebClosedEvent {
                        account_id: acc_clone.clone(),
                        completed: true,
                    },
                );
                if let Some(w) = app_handle.get_webview_window(&label_clone) {
                    let _ = w.close();
                }
                return false;
            }
            true
        });

    let _win = builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn open_3ds_webview(
    app: &AppHandle,
    account_id: String,
    challenge_url: String,
    redirect_url: String,
    order_ref: Option<String>,
) -> Result<(), String> {
    let parsed = Url::parse(&challenge_url).map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Invalid 3DS challenge URL scheme".into());
    }

    let ephemeral_dir = std::env::temp_dir().join(format!("povo-3ds-{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&ephemeral_dir);

    let label = format!("povo-3ds-{}", uuid::Uuid::new_v4().simple());
    let app_handle = app.clone();
    let label_clone = label.clone();
    let acc_clone = account_id.clone();
    let redir_clone = redirect_url.clone();
    let ord_clone = order_ref.clone();

    let completed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let completed_nav = completed.clone();

    let win = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(parsed))
        .title("3-D Secure 本人認証")
        .inner_size(520.0, 760.0)
        .center()
        .data_directory(ephemeral_dir.clone())
        // No initialization_script, no JS bridge, no tokens attached.
        .on_navigation(move |nav_url| {
            if !matches!(nav_url.scheme(), "http" | "https") {
                return false;
            }
            if matches_redirect_host_and_path(nav_url, &redir_clone) {
                if !completed_nav.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let _ = app_handle.emit(
                        "povo://3ds-complete",
                        ThreeDsCompleteEvent {
                            account_id: acc_clone.clone(),
                            order_ref: ord_clone.clone(),
                            matched_redirect: true,
                        },
                    );
                }
                if let Some(w) = app_handle.get_webview_window(&label_clone) {
                    let _ = w.close();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let app_close = app.clone();
    let acc_close = account_id;
    let ord_close = order_ref;
    let completed_close = completed;
    win.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            let _ = std::fs::remove_dir_all(&ephemeral_dir);
            if !completed_close.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = app_close.emit(
                    "povo://3ds-complete",
                    ThreeDsCompleteEvent {
                        account_id: acc_close.clone(),
                        order_ref: ord_close.clone(),
                        matched_redirect: false,
                    },
                );
            }
        }
    });

    Ok(())
}

pub fn map_account_status_to_user_status(status: Option<&str>) -> i64 {
    match status
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase())
        .as_deref()
    {
        Some(s) if s == "SUSPENDED" || s == "INACTIVE" || s.contains("SUSPEND") => 0,
        _ => 1,
    }
}

pub fn build_feature_bridge_init_script(
    kind: FeatureWebApp,
    token_opt: Option<&str>,
    email_opt: Option<&str>,
    available_kb: i64,
    user_status: i64,
) -> String {
    let bridge_name = kind.bridge_name();
    let numeric_version = FEATURE_APP_VERSION.split('-').next().unwrap_or("1.72.0");
    let ver_json = serde_json::to_string(&serde_json::json!({ "app_version": numeric_version }))
        .unwrap_or_else(|_| r#"{"app_version":"1.72.0"}"#.to_string());
    let token_str = serde_json::to_string(token_opt.unwrap_or("")).unwrap_or_else(|_| "\"\"".into());
    let email_str = serde_json::to_string(email_opt.unwrap_or("")).unwrap_or_else(|_| "\"\"".into());
    let is_povo_ai = matches!(kind, FeatureWebApp::PovoAi);

    format!(
        r#"(function() {{
  if (window[{bridge_name_json}]) return;
  const _appVer = {ver_json};
  const _token = {token_str};
  const _email = {email_str};
  const _balanceKb = {available_kb};
  const _userStatus = {user_status};
  const _isPovoAi = {is_povo_ai};
  const _safeCb = /^[A-Za-z_$][A-Za-z0-9_$]{{0,63}}$/;

  function _isAllowedOrigin() {{
    const h = (window.location && window.location.hostname || '').toLowerCase();
    return h === 'povo.jp' || h.endsWith('.povo.jp')
      || h === 'povo-innov.net' || h.endsWith('.povo-innov.net')
      || h === 'circles.life' || h.endsWith('.circles.life')
      || h === 'circleslife.co' || h.endsWith('.circleslife.co');
  }}

  const _bridge = {{
    getAppVersion: function() {{
      return JSON.stringify(_appVer);
    }},
    refreshXAuthToken: function(callbackName, promiseId) {{
      if (!_isAllowedOrigin() || !_token) return;
      if (typeof callbackName !== 'string' || !_safeCb.test(callbackName)) return;
      const fn = window[callbackName];
      if (typeof fn !== 'function') return;
      if (promiseId !== undefined && promiseId !== null) {{
        fn(String(promiseId), JSON.stringify({{ "X-Auth": _token, "promiseId": String(promiseId) }}));
      }} else {{
        fn(JSON.stringify({{ "X-Auth": _token }}));
      }}
    }},
    getCurrentUserDataStatus: function(promiseId) {{
      if (!_isAllowedOrigin()) return;
      if (typeof window.setCurrentUserDataStatus === 'function') {{
        window.setCurrentUserDataStatus(String(promiseId || 'promiseId'), {{
          availableBalance: _balanceKb,
          userStatus: _userStatus
        }});
      }}
    }},
    getUserEmailId: function(_callback) {{
      if (!_isAllowedOrigin() || !_email) return;
      if (typeof window.setUserEmailIdAndroid === 'function') {{
        window.setUserEmailIdAndroid({{ emailId: _email }});
      }}
    }},
    getPovoAIUserWhitelisted: function(_callback) {{
      if (!_isAllowedOrigin()) return;
      if (typeof window.setPovoAIUserWhitelistedAndroid === 'function') {{
        window.setPovoAIUserWhitelistedAndroid({{ isWhitelisted: true }});
      }}
    }},
    closeExploreWebview: function() {{
      window.close();
    }},
    initiateToppingPurchaseJourney: function(_promiseId, _sku) {{}},
    sendInstrumentationEvent: function(_name, _data) {{}}
  }};

  if (_isPovoAi) {{
    _bridge.shareText = function(text) {{
      if (navigator.clipboard && typeof text === 'string') {{
        navigator.clipboard.writeText(text).catch(function() {{}});
      }}
    }};
    _bridge.shareImage = function() {{}};
  }}

  window[{bridge_name_json}] = _bridge;

  window.addEventListener('DOMContentLoaded', function() {{
    if (_isAllowedOrigin() && typeof window.setPovoAIScreenStateChanged === 'function') {{
      try {{ window.setPovoAIScreenStateChanged({{ isActive: true }}); }} catch (_e) {{}}
    }}
  }});
}})();"#,
        bridge_name_json = serde_json::to_string(bridge_name).unwrap_or_else(|_| "\"POVO_ANDROID_WEB_BRIDGE\"".into()),
        ver_json = ver_json,
        token_str = token_str,
        email_str = email_str,
        available_kb = available_kb,
        user_status = user_status,
        is_povo_ai = is_povo_ai,
    )
}

pub fn open_feature_webview(
    app: &AppHandle,
    service: &Arc<PovoService>,
    account_id: String,
    kind: FeatureWebApp,
) -> Result<(), String> {
    let secret = service
        .db
        .get_account_secret(&account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Account secret not found".to_string())?;
    let token = secret
        .auth_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "認証トークンがありません。再ログインしてください。".to_string())?;

    let account_summary = service.db.get_account(&account_id).ok().flatten();
    let email = account_summary.as_ref().and_then(|a| a.email.as_deref());
    let available_kb = account_summary
        .as_ref()
        .and_then(|a| a.usage.as_ref())
        .map(|u| u.total_left_kb.round() as i64)
        .unwrap_or(0);
    let user_status = map_account_status_to_user_status(
        account_summary
            .as_ref()
            .and_then(|a| a.account_status.as_deref()),
    );

    let short_id: String = account_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(12)
        .collect();
    let label = format!("{}-{}", kind.label_prefix(), short_id);
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.close();
    }

    let init_script =
        build_feature_bridge_init_script(kind, Some(token), email, available_kb, user_status);
    let blank_url = Url::parse("about:blank").map_err(|e| e.to_string())?;
    let target_url = Url::parse(kind.url()).map_err(|e| e.to_string())?;

    let app_handle = app.clone();
    let service_clone = service.clone();
    let acc_clone = account_id.clone();

    let win = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(blank_url))
        .title(kind.title())
        .inner_size(540.0, 820.0)
        .center()
        .user_agent(MOBILE_WEBVIEW_UA)
        .data_directory(per_account_web_dir(&account_id))
        .initialization_script(&init_script)
        .on_navigation(move |nav_url| {
            let url_str = nav_url.as_str();
            if url_str == "about:blank" {
                return true;
            }
            if nav_url.scheme().eq_ignore_ascii_case("webfront") {
                if let Some(new_tok) = extract_rotated_token(url_str) {
                    let _ = service_clone.update_rotated_token(&acc_clone, &new_tok);
                }
                return false;
            }
            if let Some(ext_url) = convert_browser_scheme(url_str) {
                let _ = app_handle.opener().open_url(&ext_url, None::<&str>);
                return false;
            }
            if matches!(nav_url.scheme(), "tel" | "mailto" | "sms" | "smsto") {
                let _ = app_handle.opener().open_url(url_str, None::<&str>);
                return false;
            }
            matches!(nav_url.scheme(), "http" | "https")
        })
        .build()
        .map_err(|e| e.to_string())?;

    let domain = kind.cookie_domain();
    let auth_cookie = Cookie::build(("x-auth", token.to_string()))
        .domain(domain)
        .path("/")
        .secure(true)
        .http_only(true)
        .build();
    let ver_cookie = Cookie::build(("x-app-version", FEATURE_APP_VERSION.to_string()))
        .domain(domain)
        .path("/")
        .secure(true)
        .build();

    let _ = win.set_cookie(auth_cookie);
    let _ = win.set_cookie(ver_cookie);
    win.navigate(target_url).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_official_url_attaches_xauth_only_when_requested_and_on_povo_host() {
        let u = build_official_web_url(
            "https://shop.povo.jp/manage/payment-details?webview=1",
            Some("tok-abc"),
            Some("dev-xyz"),
            Some("/updateCardSuccess"),
            true,
        );
        assert!(u.contains("auth_token=tok-abc"));
        assert!(u.contains("device_id=dev-xyz"));
        assert!(u.contains("webview=1"));
        assert!(u.contains("return_url=%2FupdateCardSuccess"));

        let no_xauth = build_official_web_url(
            "https://shop.povo.jp/support/faq",
            Some("tok-abc"),
            Some("dev-xyz"),
            Some("/close"),
            false,
        );
        assert!(!no_xauth.contains("auth_token"));
        assert!(!no_xauth.contains("device_id"));
        assert!(no_xauth.contains("return_url=%2Fclose"));

        let external = build_official_web_url(
            "https://evil.example.com/phish",
            Some("tok-abc"),
            Some("dev-xyz"),
            Some("/close"),
            true,
        );
        assert_eq!(external, "https://evil.example.com/phish");
    }

    #[test]
    fn scheme_helpers_and_redirect_matching() {
        assert_eq!(
            extract_rotated_token("webfront://session?auth_token=new-jwt-123").as_deref(),
            Some("new-jwt-123")
        );
        assert_eq!(
            convert_browser_scheme("browser://povo.jp/browser-guide").as_deref(),
            Some("https://povo.jp/browser-guide")
        );
        let redir = Url::parse("https://povo.jp/success?result=ok&tx=1").unwrap();
        assert!(matches_redirect_host_and_path(&redir, "https://povo.jp/success"));
        let other = Url::parse("https://bank.example.jp/acs").unwrap();
        assert!(!matches_redirect_host_and_path(&other, "https://povo.jp/success"));
    }

    #[test]
    fn feature_webviews_match_apk_urls_cookies_and_bridges() {
        assert_eq!(
            FeatureWebApp::PovoAi.url(),
            "https://aistore.circles.life/ai-chatbox?tenant=povo"
        );
        assert_eq!(FeatureWebApp::PovoAi.cookie_domain(), ".circles.life");
        assert_eq!(
            FeatureWebApp::PovoAi.bridge_name(),
            "AndroidShareHandlerV1"
        );

        assert_eq!(
            FeatureWebApp::AtelierPovo.url(),
            "https://explore.povo-innov.net"
        );
        assert_eq!(
            FeatureWebApp::AtelierPovo.cookie_domain(),
            ".povo-innov.net"
        );
        assert_eq!(
            FeatureWebApp::AtelierPovo.bridge_name(),
            "POVO_ANDROID_WEB_BRIDGE"
        );

        assert_eq!(map_account_status_to_user_status(Some("ACTIVE")), 1);
        assert_eq!(map_account_status_to_user_status(None), 1);
        assert_eq!(map_account_status_to_user_status(Some("SUSPENDED")), 0);
        assert_eq!(map_account_status_to_user_status(Some("INACTIVE")), 0);

        let atelier_script = build_feature_bridge_init_script(
            FeatureWebApp::AtelierPovo,
            Some("tok-1"),
            Some("user@example.invalid"),
            1048576,
            1,
        );
        assert!(atelier_script.contains("POVO_ANDROID_WEB_BRIDGE"));
        assert!(atelier_script.contains("refreshXAuthToken"));
        assert!(atelier_script.contains("getPovoAIUserWhitelisted"));
        assert!(atelier_script.contains("setCurrentUserDataStatus"));
        assert!(atelier_script.contains("const _userStatus = 1;"));
    }
}
