use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::fs;
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

// The product name and the hosted repository slug are independent.
pub const REPO_URL: &str = "https://github.com/Puxora/ruxhop";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const API_LATEST_RELEASE: &str = "https://api.github.com/repos/Puxora/ruxhop/releases/latest";
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    Nsis,
    Portable,
    Manual,
}

impl InstallMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nsis => "nsis",
            Self::Portable => "portable",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct UpdateProgress {
    pub stage: &'static str,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct InstallRequest {
    pub version: String,
    download_url: String,
    checksum_url: String,
    asset_name: String,
    install_mode: InstallMode,
}

#[derive(Debug, Clone)]
pub struct StagedUpdate {
    pub version: String,
    pub install_mode: InstallMode,
    pub file_path: PathBuf,
    pub expected_sha256: String,
}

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

pub fn detect_install_mode_for_exe(exe_path: &Path) -> InstallMode {
    if !cfg!(windows) {
        return InstallMode::Manual;
    }
    let Some(dir) = exe_path.parent() else {
        return InstallMode::Manual;
    };
    if dir.join("uninstall.exe").is_file() {
        return InstallMode::Nsis;
    }
    if is_dir_writable(dir) {
        InstallMode::Portable
    } else {
        InstallMode::Manual
    }
}

pub fn detect_install_mode() -> InstallMode {
    std::env::current_exe()
        .ok()
        .map(|exe| detect_install_mode_for_exe(&exe))
        .unwrap_or(InstallMode::Manual)
}

fn is_dir_writable(dir: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".ruxhop-write-probe-")
        .tempfile_in(dir)
        .is_ok()
}

fn pick_asset_for(
    assets: &[Value],
    platform: &str,
    arch: &str,
    mode: InstallMode,
) -> Option<UpdateAsset> {
    let preferred: &[&str] = match (platform, mode) {
        ("windows", InstallMode::Nsis) => &[
            "-windows-x64-setup.exe",
            "-windows-x64-portable.exe",
            ".exe",
            ".msi",
            ".zip",
        ],
        ("windows", _) => &[
            "-windows-x64-portable.exe",
            "-windows-x64-setup.exe",
            ".exe",
            ".msi",
            ".zip",
        ],
        ("macos", _) => &[".dmg", ".app.tar.gz", ".zip"],
        _ => &[".appimage", ".deb", ".rpm", ".tar.gz"],
    };
    let macos_arch = match (platform, arch) {
        ("macos", "aarch64") => Some("-macos-arm64."),
        ("macos", "x86_64") => Some("-macos-x64."),
        _ => None,
    };

    for ext in preferred {
        for asset in assets {
            let raw_name = asset["name"].as_str().unwrap_or_default();
            let name = raw_name.to_ascii_lowercase();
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
                return Some(UpdateAsset {
                    name: raw_name.to_owned(),
                    url: url.to_owned(),
                });
            }
        }
    }
    None
}

fn pick_checksum_url(assets: &[Value]) -> Option<String> {
    for asset in assets {
        let name = asset["name"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.ends_with("sha256sums.txt") || name == "sha256sums" {
            let url = asset["browser_download_url"].as_str().unwrap_or_default();
            if is_allowed_url(url) {
                return Some(url.to_owned());
            }
        }
    }
    None
}

pub fn parse_sha256_manifest(manifest: &str, target_asset: &str) -> Option<String> {
    let target = target_asset.trim().to_ascii_lowercase();
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        let rest = file.trim_start_matches('*');
        let file_name = Path::new(rest)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(rest)
            .to_ascii_lowercase();
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && file_name == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn compute_file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path).context("updateDownloadFailed")?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).context("updateDownloadFailed")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn build_http_client(timeout: Duration) -> Result<Client> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    Client::builder()
        .redirect(Policy::limited(8))
        .https_only(true)
        .timeout(timeout)
        .user_agent(format!("RuxHop/{CURRENT_VERSION}"))
        .build()
        .context("updateCheckFailed")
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
    check_latest_with_installer().await.map(|(info, _)| info)
}

pub async fn check_latest_with_installer() -> Result<(Value, Option<InstallRequest>)> {
    let client = build_http_client(Duration::from_secs(10))?;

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
        return Ok((
            json!({
                "current": CURRENT_VERSION,
                "latest": CURRENT_VERSION,
                "available": false,
                "url": REPO_URL,
                "installMode": "manual",
                "canSelfUpdate": false,
            }),
            None,
        ));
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
    let mode = detect_install_mode();
    let assets = data["assets"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let selected = pick_asset_for(assets, std::env::consts::OS, std::env::consts::ARCH, mode);
    let installer = selected
        .as_ref()
        .zip(pick_checksum_url(assets))
        .filter(|(asset, checksum_url)| {
            let package_kind = match mode {
                InstallMode::Nsis => "setup",
                InstallMode::Portable => "portable",
                InstallMode::Manual => return false,
            };
            let prefix = format!("{REPO_URL}/releases/download/{tag}");
            cfg!(windows)
                && available
                && asset.name == format!("RuxHop-{latest}-Windows-x64-{package_kind}.exe")
                && asset.url == format!("{prefix}/{}", asset.name)
                && checksum_url == &format!("{prefix}/RuxHop-{latest}-SHA256SUMS.txt")
        })
        .map(|(asset, checksum_url)| InstallRequest {
            version: latest.to_owned(),
            download_url: asset.url.clone(),
            checksum_url,
            asset_name: asset.name.clone(),
            install_mode: mode,
        });

    let notes = data["body"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(2000)
        .collect::<String>();
    let published_at = data["published_at"].as_str().unwrap_or_default();

    let info = json!({
        "current": CURRENT_VERSION,
        "latest": latest,
        "available": available,
        "url": html_url,
        "downloadUrl": selected.as_ref().map(|a| a.url.as_str()),
        "installMode": if installer.is_some() { mode.as_str() } else { "manual" },
        "canSelfUpdate": installer.is_some(),
        "notes": notes,
        "publishedAt": published_at,
    });
    Ok((info, installer))
}

fn sanitize_asset_name(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    ensure!(
        !trimmed.is_empty()
            && trimmed.len() <= 128
            && !trimmed.contains(['/', '\\', ':', '\0'])
            && !trimmed.starts_with('.'),
        "invalid"
    );
    Ok(trimmed)
}

async fn fetch_expected_sha256(
    client: &Client,
    checksum_url: &str,
    asset_name: &str,
) -> Result<String> {
    ensure!(is_allowed_url(checksum_url), "invalid");
    let response = client
        .get(checksum_url)
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("updateDownloadFailed"))?;
    ensure!(response.status().is_success(), "updateDownloadFailed");
    let bytes = response
        .bytes()
        .await
        .map_err(|_| anyhow::anyhow!("updateDownloadFailed"))?;
    ensure!(bytes.len() <= MAX_CHECKSUM_BYTES, "updateChecksum");
    let text = std::str::from_utf8(&bytes).map_err(|_| anyhow::anyhow!("updateChecksum"))?;
    parse_sha256_manifest(text, asset_name).ok_or_else(|| anyhow::anyhow!("updateChecksum"))
}

pub async fn download_and_verify<F>(
    req: InstallRequest,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<StagedUpdate>
where
    F: FnMut(UpdateProgress),
{
    ensure!(cfg!(windows), "updateUnsupported");
    ensure!(req.install_mode != InstallMode::Manual, "updateUnsupported");
    ensure!(is_allowed_url(&req.download_url), "invalid");
    ensure!(is_allowed_url(&req.checksum_url), "invalid");
    let asset_name = sanitize_asset_name(&req.asset_name)?;

    let current_exe = std::env::current_exe().context("updateInstallFailed")?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("updateInstallFailed"))?;

    let target_dir = match req.install_mode {
        InstallMode::Portable => exe_dir.to_path_buf(),
        InstallMode::Nsis => std::env::temp_dir(),
        InstallMode::Manual => bail!("updateUnsupported"),
    };

    on_progress(UpdateProgress {
        stage: "downloading",
        downloaded: 0,
        total: None,
        percent: Some(0),
    });

    let client = build_http_client(Duration::from_secs(300))?;
    let expected_sha = fetch_expected_sha256(&client, &req.checksum_url, asset_name).await?;

    if cancel.load(Ordering::Relaxed) {
        bail!("updateCancelled");
    }

    let mut response = client
        .get(&req.download_url)
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("updateDownloadFailed"))?;
    ensure!(response.status().is_success(), "updateDownloadFailed");

    let total = response.content_length();
    if let Some(len) = total {
        ensure!(len > 0 && len <= MAX_DOWNLOAD_BYTES, "updateDownloadFailed");
    }

    let mut file = tempfile::Builder::new()
        .prefix(".ruxhop-update-")
        .suffix(".exe")
        .tempfile_in(target_dir)
        .context("updateDownloadFailed")?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_reported_pct: Option<u8> = Some(0);

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("updateDownloadFailed"))?
    {
        if cancel.load(Ordering::Relaxed) {
            bail!("updateCancelled");
        }
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        ensure!(downloaded <= MAX_DOWNLOAD_BYTES, "updateDownloadFailed");
        file.write_all(&chunk).context("updateDownloadFailed")?;
        hasher.update(&chunk);

        let percent = total.map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
        if percent != last_reported_pct || total.is_none() {
            last_reported_pct = percent;
            on_progress(UpdateProgress {
                stage: "downloading",
                downloaded,
                total,
                percent,
            });
        }
    }
    file.flush().context("updateDownloadFailed")?;

    if cancel.load(Ordering::Relaxed) {
        bail!("updateCancelled");
    }

    on_progress(UpdateProgress {
        stage: "verifying",
        downloaded,
        total: total.or(Some(downloaded)),
        percent: Some(100),
    });

    let actual_sha = hex::encode(hasher.finalize());
    ensure!(actual_sha == expected_sha, "updateChecksum");

    let (_, file_path) = file.keep().context("updateDownloadFailed")?;

    Ok(StagedUpdate {
        version: req.version,
        install_mode: req.install_mode,
        file_path,
        expected_sha256: expected_sha,
    })
}

pub fn apply_staged_update(staged: &StagedUpdate) -> Result<()> {
    ensure!(cfg!(windows), "updateUnsupported");
    ensure!(staged.file_path.is_file(), "updateStagedMissing");
    let actual_sha = compute_file_sha256(&staged.file_path)?;
    ensure!(actual_sha == staged.expected_sha256, "updateChecksum");

    let current_exe = std::env::current_exe().context("updateInstallFailed")?;
    apply_windows_update(staged.install_mode, &current_exe, &staged.file_path)
}

#[cfg(any(windows, test))]
fn portable_backup_path(executable: &Path, pid: u32) -> PathBuf {
    executable.with_file_name(format!(".ruxhop-old-{pid}.exe"))
}

#[cfg(any(windows, test))]
fn nsis_update_command(installer: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(installer);
    command.args(["/S", "/UPDATE", "/R"]);
    command
}

#[cfg(windows)]
fn apply_windows_update(mode: InstallMode, current_exe: &Path, downloaded: &Path) -> Result<()> {
    let pid = std::process::id();
    match mode {
        InstallMode::Portable => {
            let backup_path = portable_backup_path(current_exe, pid);
            let _ = fs::remove_file(&backup_path);

            fs::rename(current_exe, &backup_path).context("updateInstallFailed")?;
            if let Err(err) = fs::rename(downloaded, current_exe) {
                let _ = fs::rename(&backup_path, current_exe);
                return Err(err).context("updateInstallFailed");
            }

            if let Err(err) = std::process::Command::new(current_exe)
                .arg("--wait-pid")
                .arg(pid.to_string())
                .spawn()
            {
                fs::rename(current_exe, downloaded).context("updateInstallFailed")?;
                fs::rename(&backup_path, current_exe).context("updateInstallFailed")?;
                return Err(err).context("updateInstallFailed");
            }
            Ok(())
        }
        InstallMode::Nsis => {
            nsis_update_command(downloaded)
                .spawn()
                .context("updateInstallFailed")?;
            Ok(())
        }
        InstallMode::Manual => bail!("updateUnsupported"),
    }
}

#[cfg(not(windows))]
fn apply_windows_update(_mode: InstallMode, _current_exe: &Path, _downloaded: &Path) -> Result<()> {
    bail!("updateUnsupported")
}

#[cfg(any(windows, test))]
fn parse_wait_pid<I, S>(args: I) -> Option<u32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut args = args.into_iter().skip(1);
    args.find(|arg| arg.as_ref() == "--wait-pid")?;
    args.next()?.as_ref().parse().ok().filter(|pid| *pid > 0)
}

#[cfg(windows)]
pub fn wait_for_previous_instance<I, S>(args: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    let Some(pid) = parse_wait_pid(args) else {
        return;
    };
    // SAFETY: OpenProcess/WaitForSingleObject/CloseHandle are standard Win32 calls with a checked handle.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let _ = WaitForSingleObject(handle, 15_000);
            CloseHandle(handle);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let old_path = portable_backup_path(&exe, pid);
        for _ in 0..8 {
            if !old_path.exists() || fs::remove_file(&old_path).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}

#[cfg(not(windows))]
pub fn wait_for_previous_instance<I, S>(_args: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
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
        assert!(
            pick_asset_for(
                list.as_array().unwrap(),
                std::env::consts::OS,
                std::env::consts::ARCH,
                InstallMode::Portable
            )
            .is_none()
        );
    }

    #[test]
    fn selects_the_macos_package_for_the_running_architecture() {
        let arm = "RuxHop-0.5.5-macOS-arm64.zip";
        let intel = "RuxHop-0.5.5-macOS-x64.zip";
        let assets = [arm, intel].map(|name| {
            json!({"name": name, "browser_download_url": format!("{REPO_URL}/releases/download/v0.5.5/{name}")})
        });
        let chosen = |arch| {
            pick_asset_for(&assets, "macos", arch, InstallMode::Manual)
                .unwrap()
                .url
        };
        assert!(chosen("aarch64").ends_with(arm));
        assert!(chosen("x86_64").ends_with(intel));
        assert!(pick_asset_for(&assets[..1], "macos", "x86_64", InstallMode::Manual).is_none());
    }

    #[test]
    fn selects_matching_windows_asset_by_install_mode() {
        let setup = "RuxHop-0.5.6-Windows-x64-setup.exe";
        let portable = "RuxHop-0.5.6-Windows-x64-portable.exe";
        let assets = [setup, portable].map(|name| {
            json!({"name": name, "browser_download_url": format!("{REPO_URL}/releases/download/v0.5.6/{name}")})
        });
        assert!(
            pick_asset_for(&assets, "windows", "x86_64", InstallMode::Portable)
                .unwrap()
                .name
                .ends_with(portable)
        );
        assert!(
            pick_asset_for(&assets, "windows", "x86_64", InstallMode::Nsis)
                .unwrap()
                .name
                .ends_with(setup)
        );
    }

    #[test]
    fn parses_sha256_manifest_for_target_asset() {
        let hash = "a".repeat(64);
        let other = "b".repeat(64);
        let manifest = format!(
            "{other}  RuxHop-0.5.6-macOS-arm64.dmg\n{hash} *./RuxHop-0.5.6-Windows-x64-portable.exe\n"
        );
        assert_eq!(
            parse_sha256_manifest(&manifest, "RuxHop-0.5.6-Windows-x64-portable.exe").as_deref(),
            Some(hash.as_str())
        );
        assert!(parse_sha256_manifest(&manifest, "missing.exe").is_none());
    }

    #[test]
    fn portable_relaunch_derives_the_backup_path_from_the_executable_and_pid() {
        let pid = parse_wait_pid(["ruxhop.exe", "--wait-pid", "4242"]).unwrap();
        let dir = Path::new("Tools");
        assert_eq!(
            portable_backup_path(&dir.join("ruxhop.exe"), pid),
            dir.join(".ruxhop-old-4242.exe")
        );
        assert_eq!(parse_wait_pid(["ruxhop.exe", "--wait-pid", "0"]), None);
        assert_eq!(parse_wait_pid(["ruxhop.exe", "--wait-pid"]), None);
    }

    #[test]
    fn nsis_updates_are_silent_and_relaunch_after_installing() {
        let command = nsis_update_command(Path::new("RuxHop-setup.exe"));
        assert_eq!(command.get_program(), "RuxHop-setup.exe");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["/S", "/UPDATE", "/R"]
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
        assert_eq!(
            pick_asset_for(
                assets.as_array().unwrap(),
                std::env::consts::OS,
                std::env::consts::ARCH,
                InstallMode::Portable
            )
            .map(|a| a.url),
            Some(asset_url)
        );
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
