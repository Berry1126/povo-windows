use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::models::{ReleaseCheckResult, UpdateProgressEvent};

const REPO_API_URL: &str = "https://api.github.com/repos/Berry1126/povo-windows/releases/latest";

#[derive(Debug, Clone, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    published_at: Option<String>,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch_str = parts.next()?.split('-').next()?;
    let patch = patch_str.parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_installed_mode() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    dir.join("uninstall.exe").exists()
}

pub fn select_release_asset<'a>(
    assets: &'a [GithubAsset],
    installed: bool,
) -> Option<&'a GithubAsset> {
    let find_setup = || {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
    };
    let find_zip = || {
        assets.iter().find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".zip") && lower.contains("portable")
        })
    };
    if installed {
        find_setup().or_else(find_zip)
    } else {
        find_zip().or_else(find_setup)
    }
}

pub fn parse_sha256sums(sums_text: &str, asset_name: &str) -> Option<String> {
    for raw_line in sums_text.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        let clean_name = name.trim_start_matches('*');
        if clean_name.eq_ignore_ascii_case(asset_name) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn compute_sha256_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{:02x}", b)).collect())
}

fn fetch_latest_release() -> Result<Option<GithubRelease>, String> {
    let resp = ureq::get(REPO_API_URL)
        .set("User-Agent", "povo-windows-updater")
        .set("Accept", "application/vnd.github+json")
        .call();

    match resp {
        Ok(r) => {
            let release: GithubRelease = r.into_json().map_err(|e| e.to_string())?;
            Ok(Some(release))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(format!("更新確認に失敗しました: {}", e)),
    }
}

pub fn check_latest_release_blocking() -> Result<ReleaseCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let installed = is_installed_mode();
    let install_mode = if installed {
        "installer".to_string()
    } else {
        "portable".to_string()
    };

    match fetch_latest_release()? {
        Some(release) => {
            let latest = release.tag_name.trim_start_matches('v').to_string();
            let has_update = match (parse_semver(&current), parse_semver(&latest)) {
                (Some(cur), Some(lat)) => lat > cur,
                _ => false,
            };
            let asset = select_release_asset(&release.assets, installed);
            let sha256_url = release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
                .map(|a| a.browser_download_url.clone());

            Ok(ReleaseCheckResult {
                current_version: current,
                latest_version: Some(latest),
                has_update,
                release_url: Some(release.html_url),
                published_at: release.published_at,
                notes: release.body,
                asset_name: asset.map(|a| a.name.clone()),
                download_url: asset.map(|a| a.browser_download_url.clone()),
                sha256_url,
                install_mode,
            })
        }
        None => Ok(ReleaseCheckResult {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: Some("https://github.com/Berry1126/povo-windows/releases".into()),
            published_at: None,
            notes: Some("リリースはまだ公開されていません。".into()),
            asset_name: None,
            download_url: None,
            sha256_url: None,
            install_mode,
        }),
    }
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
) {
    let percent = total_bytes.and_then(|total| {
        if total == 0 {
            None
        } else {
            Some(((downloaded_bytes.saturating_mul(100)) / total).min(100) as u8)
        }
    });
    let _ = app.emit(
        "povo://update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            downloaded_bytes,
            total_bytes,
            percent,
        },
    );
}

fn download_to_file(
    app: &AppHandle,
    url: &str,
    dest: &Path,
) -> Result<(), String> {
    let resp = ureq::get(url)
        .set("User-Agent", "povo-windows-updater")
        .call()
        .map_err(|e| format!("ダウンロードに失敗しました: {}", e))?;

    let total_bytes = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok());

    let mut reader = resp.into_reader();
    let mut out = File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = [0_u8; 32 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit: u64 = 0;

    emit_progress(app, "downloading", 0, total_bytes);
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded += n as u64;
        if downloaded - last_emit >= 128 * 1024 {
            emit_progress(app, "downloading", downloaded, total_bytes);
            last_emit = downloaded;
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    emit_progress(app, "downloading", downloaded, total_bytes);
    Ok(())
}

fn extract_exe_from_zip(zip_path: &Path, out_exe: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.name().to_ascii_lowercase().ends_with(".exe") {
            let mut out = File::create(out_exe).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("ZIP 内に実行ファイルが見つかりませんでした。".into())
}

fn spawn_hidden_cmd(script_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("更新スクリプトの起動に失敗しました: {}", e))?;
    }
    #[cfg(not(windows))]
    {
        let _ = script_path;
        return Err("Portable self-update is only supported on Windows".into());
    }
    Ok(())
}

pub fn download_and_apply_update(app: &AppHandle) -> Result<(), String> {
    emit_progress(app, "checking", 0, None);
    let check = check_latest_release_blocking()?;
    if !check.has_update {
        return Err("すでに最新バージョンです。".into());
    }
    let asset_name = check
        .asset_name
        .ok_or_else(|| "このリリースに適用可能な配布ファイルが見つかりません。".to_string())?;
    let download_url = check
        .download_url
        .ok_or_else(|| "ダウンロード URL が取得できませんでした。".to_string())?;

    let update_dir = std::env::temp_dir().join("povo-windows-update");
    std::fs::create_dir_all(&update_dir).map_err(|e| e.to_string())?;
    let downloaded_path: PathBuf = update_dir.join(&asset_name);

    download_to_file(app, &download_url, &downloaded_path)?;

    emit_progress(app, "verifying", 0, None);
    if let Some(sha_url) = check.sha256_url {
        let resp = ureq::get(&sha_url)
            .set("User-Agent", "povo-windows-updater")
            .call()
            .map_err(|e| format!("SHA256SUMS.txt の取得に失敗しました: {}", e))?;
        let sums_text = resp.into_string().map_err(|e| e.to_string())?;
        let expected = parse_sha256sums(&sums_text, &asset_name)
            .ok_or_else(|| format!("SHA256SUMS.txt に {} のハッシュがありません。", asset_name))?;
        let actual = compute_sha256_hex(&downloaded_path)?;
        if actual != expected {
            let _ = std::fs::remove_file(&downloaded_path);
            return Err(format!(
                "SHA-256 検証に失敗しました (expected {}, got {})",
                expected, actual
            ));
        }
    }

    emit_progress(app, "applying", 0, None);
    if asset_name.to_ascii_lowercase().ends_with(".exe") {
        Command::new(&downloaded_path)
            .spawn()
            .map_err(|e| format!("インストーラーの起動に失敗しました: {}", e))?;
        app.exit(0);
        return Ok(());
    }

    if asset_name.to_ascii_lowercase().ends_with(".zip") {
        let new_exe = update_dir.join("povo-windows-new.exe");
        extract_exe_from_zip(&downloaded_path, &new_exe)?;
        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let pid = std::process::id();
        let script_path = update_dir.join("apply-update.cmd");

        let script = format!(
            "@echo off\r\n\
             :waitloop\r\n\
             tasklist /FI \"PID eq {pid}\" 2>NUL | find /I \"{pid}\" >NUL\r\n\
             if not errorlevel 1 (\r\n\
               timeout /t 1 /nobreak >NUL\r\n\
               goto waitloop\r\n\
             )\r\n\
             move /Y \"{new_exe}\" \"{current_exe}\"\r\n\
             start \"\" \"{current_exe}\"\r\n\
             del \"%~f0\"\r\n",
            pid = pid,
            new_exe = new_exe.to_string_lossy(),
            current_exe = current_exe.to_string_lossy(),
        );
        std::fs::write(&script_path, script).map_err(|e| e.to_string())?;
        spawn_hidden_cmd(&script_path)?;
        app.exit(0);
        return Ok(());
    }

    Err(format!("未対応の配布形式です: {}", asset_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sha256sums_finds_matching_asset() {
        let sums = "\u{feff}0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  povo-manager_1.0.2_x64-setup.exe\r\n\
                    fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 *povo-windows-1.0.2-portable-x64.zip\r\n";
        assert_eq!(
            parse_sha256sums(sums, "povo-manager_1.0.2_x64-setup.exe").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            parse_sha256sums(sums, "povo-windows-1.0.2-portable-x64.zip").as_deref(),
            Some("fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210")
        );
        assert!(parse_sha256sums(sums, "missing.exe").is_none());
    }

    #[test]
    fn select_release_asset_prefers_mode() {
        let assets = vec![
            GithubAsset {
                name: "povo-manager_1.0.2_x64-setup.exe".into(),
                browser_download_url: "https://example.invalid/setup.exe".into(),
            },
            GithubAsset {
                name: "povo-windows-1.0.2-portable-x64.zip".into(),
                browser_download_url: "https://example.invalid/portable.zip".into(),
            },
        ];
        assert_eq!(
            select_release_asset(&assets, true).map(|a| a.name.as_str()),
            Some("povo-manager_1.0.2_x64-setup.exe")
        );
        assert_eq!(
            select_release_asset(&assets, false).map(|a| a.name.as_str()),
            Some("povo-windows-1.0.2-portable-x64.zip")
        );
    }

    #[test]
    fn compute_sha256_hex_matches_known_vector() {
        let path = std::env::temp_dir().join(format!("sha-test-{}.bin", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"abc").unwrap();
        let hex = compute_sha256_hex(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
