use serde::Deserialize;

use crate::models::ReleaseCheckResult;

const REPO_API_URL: &str = "https://api.github.com/repos/Berry1126/povo-windows/releases/latest";

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    published_at: Option<String>,
    body: Option<String>,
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

pub fn check_latest_release_blocking() -> Result<ReleaseCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let resp = ureq::get(REPO_API_URL)
        .set("User-Agent", "povo-windows-updater")
        .set("Accept", "application/vnd.github+json")
        .call();

    match resp {
        Ok(r) => {
            let release: GithubRelease = r.into_json().map_err(|e| e.to_string())?;
            let latest = release.tag_name.trim_start_matches('v').to_string();
            let has_update = match (parse_semver(&current), parse_semver(&latest)) {
                (Some(cur), Some(lat)) => lat > cur,
                _ => false,
            };
            Ok(ReleaseCheckResult {
                current_version: current,
                latest_version: Some(latest),
                has_update,
                release_url: Some(release.html_url),
                published_at: release.published_at,
                notes: release.body,
            })
        }
        Err(ureq::Error::Status(404, _)) => Ok(ReleaseCheckResult {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: Some("https://github.com/Berry1126/povo-windows/releases".into()),
            published_at: None,
            notes: Some("リリースはまだ公開されていません。".into()),
        }),
        Err(e) => Err(format!("更新確認に失敗しました: {}", e)),
    }
}
