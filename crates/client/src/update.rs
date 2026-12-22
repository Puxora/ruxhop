use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use std::time::Duration;

// The product name and the hosted repository slug are independent.
pub const REPO_URL: &str = "https://github.com/Puxora/ruxhop";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const API_LATEST_RELEASE: &str = "https://api.github.com/repos/Puxora/ruxhop/releases/latest";

pub fn is_allowed_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"')
    {
        return false;
    }
    if let Some(origin) = option_env!("VITE_RUXHOP_PUBLIC_URL")
        && origin.starts_with("https://")
        && trimmed == format!("{}/?login", origin.trim_end_matches('/'))
    {
        return true;
    }
    trimmed == REPO_URL
        || trimmed.starts_with(&format!("{REPO_URL}/"))
        || trimmed.starts_with("https://objects.githubusercontent.com/")
        || trimmed.starts_with("https://release-assets.githubusercontent.com/")
}

pub fn open_allowed_url(raw: &str) -> Result<()> {
    ensure!(is_allowed_url(raw), "invalid");
    launch_browser(raw.trim())
}

#[cfg(windows)]
pub(crate) fn launch_browser(url: &str) -> Result<()> {
    use windows_sys::Win32::{
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };
    // Only called with a validated update URL or a URL built by BrowserFlow.
    ensure!(!url.contains('\0'), "invalid");
    let target = url.encode_utf16().chain([0]).collect::<Vec<_>>();
    // Shell extensions may require STA. Keep COM independent of Tauri/Tokio workers.
    std::thread::Builder::new()
        .name("ruxhop-browser".into())
        .spawn(move || {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                lpVerb: windows_sys::core::w!("open"),
                lpFile: target.as_ptr(),
                nShow: SW_SHOWNORMAL,
                ..Default::default()
            };
            // SAFETY: target and the nul-terminated verb are valid for the full
            // synchronous shell call. COM is released on this same thread.
            unsafe {
                let flags = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
                ensure!(CoInitializeEx(std::ptr::null(), flags) >= 0, "browserOpen");
                let opened = ShellExecuteExW(&mut info);
                CoUninitialize();
                ensure!(opened != 0, "browserOpen");
            }
            Ok(())
        })?
        .join()
        .map_err(|_| anyhow::anyhow!("browserOpen"))?
}

#[cfg(not(windows))]
pub(crate) fn launch_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    let command = "open";
    #[cfg(not(target_os = "macos"))]
    let command = "xdg-open";
    let status = std::process::Command::new(command)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    ensure!(status.success(), "browserOpen");
    Ok(())
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let stripped = raw.trim().trim_start_matches(['v', 'V']);
    let core = stripped.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn pick_asset_url(assets: &[Value]) -> Option<String> {
    pick_asset_url_for(assets, std::env::consts::OS, std::env::consts::ARCH)
}

fn pick_asset_url_for(assets: &[Value], platform: &str, arch: &str) -> Option<String> {
    let preferred: &[&str] = match platform {
        "windows" => &[
            "-windows-x64-portable.exe",
            "-windows-x64-setup.exe",
            ".exe",
            ".msi",
            ".zip",
        ],
        "macos" => &[".dmg", ".app.tar.gz", ".zip"],
        _ => &[".appimage", ".deb", ".rpm", ".tar.gz"],
    };
    let macos_arch = match (platform, arch) {
        ("macos", "aarch64") => Some("-macos-arm64."),
        ("macos", "x86_64") => Some("-macos-x64."),
        _ => None,
    };

    for ext in preferred {
        for asset in assets {
            let name = asset["name"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if name.starts_with("ruxhop-cli") || name.contains("skill") || !name.ends_with(ext) {
                continue;
            }
            if name.contains("-macos-") && !macos_arch.is_some_and(|marker| name.contains(marker)) {
                continue;
            }
            // The unversioned macOS ZIP in v0.5.4 was built for Apple Silicon.
            if name == "ruxhop-macos.zip" && (platform != "macos" || arch != "aarch64") {
                continue;
            }
            let url = asset["browser_download_url"].as_str().unwrap_or_default();
            if is_allowed_url(url) {
                return Some(url.to_owned());
            }
        }
    }
    None
}

fn release_exists(status: u16, remaining: Option<&str>) -> Result<bool> {
    match status {
        200 => Ok(true),
        404 => Ok(false),
        429 => bail!("updateRate"),
        403 if remaining == Some("0") => bail!("updateRate"),
        _ => bail!("updateCheckFailed"),
    }
}

pub async fn check_latest() -> Result<Value> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let client = Client::builder()
        .redirect(Policy::limited(5))
        .timeout(Duration::from_secs(10))
        .user_agent(format!("RuxHop/{CURRENT_VERSION}"))
        .build()
        .context("updateCheckFailed")?;

    let response = client
        .get(API_LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("updateCheckFailed"))?;

    let remaining = response
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok());
    if !release_exists(response.status().as_u16(), remaining)? {
        return Ok(json!({
            "current": CURRENT_VERSION,
            "latest": CURRENT_VERSION,
            "available": false,
            "url": REPO_URL,
        }));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|_| anyhow::anyhow!("updateCheckFailed"))?;
    ensure!(bytes.len() <= 512 * 1024, "updateCheckFailed");

    let data: Value =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("updateCheckFailed"))?;
    let tag = data["tag_name"].as_str().unwrap_or(CURRENT_VERSION).trim();
    let latest = tag.trim_start_matches(['v', 'V']);
    let available = is_newer(latest, CURRENT_VERSION);
    let html_url = data["html_url"]
        .as_str()
        .filter(|u| is_allowed_url(u))
        .unwrap_or(REPO_URL);
    let download_url = data["assets"]
        .as_array()
        .and_then(|arr| pick_asset_url(arr));
    let notes = data["body"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(2000)
        .collect::<String>();
    let published_at = data["published_at"].as_str().unwrap_or_default();

    Ok(json!({
        "current": CURRENT_VERSION,
        "latest": latest,
        "available": available,
        "url": html_url,
        "downloadUrl": download_url,
        "notes": notes,
        "publishedAt": published_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_updates_skip_cli_and_skill_packages() {
        let list = serde_json::json!([
            {"name":"ruxhop-cli-0.4.0-windows-x86_64.exe","browser_download_url":"https://github.com/user/project/releases/download/v0.4.0/ruxhop.exe"},
            {"name":"ruxhop-skill.zip","browser_download_url":"https://github.com/user/project/releases/download/v0.4.0/ruxhop-skill.zip"},
            {"name":"ruxhop-cli-0.4.0-linux-aarch64.tar.gz","browser_download_url":"https://github.com/user/project/releases/download/v0.4.0/ruxhop.tar.gz"}
        ]);
        assert!(super::pick_asset_url(list.as_array().unwrap()).is_none());
    }

    #[test]
    fn selects_the_macos_package_for_the_running_architecture() {
        let arm = "RuxHop-0.5.5-macOS-arm64.zip";
        let intel = "RuxHop-0.5.5-macOS-x64.zip";
        let assets = [arm, intel].map(|name| {
            json!({"name": name, "browser_download_url": format!("{REPO_URL}/releases/download/v0.5.5/{name}")})
        });
        let chosen = |arch| pick_asset_url_for(&assets, "macos", arch).unwrap();
        assert!(chosen("aarch64").ends_with(arm));
        assert!(chosen("x86_64").ends_with(intel));
        assert_eq!(pick_asset_url_for(&assets[..1], "macos", "x86_64"), None);
    }

    #[test]
    fn keeps_the_portable_download_as_the_windows_update_target() {
        let setup = "RuxHop-0.5.5-Windows-x64-setup.exe";
        let portable = "RuxHop-0.5.5-Windows-x64-portable.exe";
        let assets = [setup, portable].map(|name| {
            json!({"name": name, "browser_download_url": format!("{REPO_URL}/releases/download/v0.5.5/{name}")})
        });
        assert!(
            pick_asset_url_for(&assets, "windows", "x86_64")
                .unwrap()
                .ends_with(portable)
        );
    }

    #[test]
    fn distinguish_rate_limits_from_missing_releases() {
        assert!(release_exists(200, Some("0")).unwrap());
        assert!(!release_exists(404, None).unwrap());
        assert_eq!(
            release_exists(403, Some("0")).unwrap_err().to_string(),
            "updateRate"
        );
        assert_eq!(
            release_exists(429, None).unwrap_err().to_string(),
            "updateRate"
        );
        assert_eq!(
            release_exists(403, None).unwrap_err().to_string(),
            "updateCheckFailed"
        );
    }

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer("v0.2.1", "0.2.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(is_newer("v0.3.0-beta.1", "0.2.9"));
    }

    #[test]
    fn desktop_and_browser_link_to_the_same_release_repository() {
        let package: Value = serde_json::from_str(include_str!("../../../package.json")).unwrap();
        assert_eq!(package["repository"], REPO_URL);
        let asset_name = if cfg!(windows) {
            "RuxHop.exe"
        } else if cfg!(target_os = "macos") {
            "RuxHop.dmg"
        } else {
            "RuxHop.AppImage"
        };
        let asset_url = format!("{REPO_URL}/releases/download/v{CURRENT_VERSION}/{asset_name}");
        let assets = json!([{ "name": asset_name, "browser_download_url": &asset_url }]);
        assert_eq!(pick_asset_url(assets.as_array().unwrap()), Some(asset_url));
        let repo = REPO_URL.strip_prefix("https://github.com/").unwrap();
        assert_eq!(
            API_LATEST_RELEASE,
            format!("https://api.github.com/repos/{repo}/releases/latest")
        );
    }

    #[test]
    fn url_allowlist_blocks_untrusted_targets() {
        assert!(is_allowed_url(REPO_URL));
        assert!(is_allowed_url(&format!("{REPO_URL}/releases/tag/v0.2.1")));
        assert!(!is_allowed_url("https://evil.example.com/ruxhop"));
        assert!(!is_allowed_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_allowed_url(&format!("{REPO_URL} \"& calc")));
    }
}
