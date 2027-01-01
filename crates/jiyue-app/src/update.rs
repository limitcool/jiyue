//! Self-updating module for Jiyue (霁月).
//!
//! Provides clean, lightweight auto-update checks via GitHub Releases API, asset matching
//! for the current operating system and architecture, stream downloading with progress reports,
//! SHA-256 verification against `SHA256SUMS`, and silent in-place installation on Windows.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
#[cfg(not(feature = "no-self-update"))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_REPO_OWNER: &str = "limitcool";
pub const DEFAULT_REPO_NAME: &str = "jiyue";
#[cfg(not(feature = "no-self-update"))]
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Release asset descriptor returned by GitHub API.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

/// Release metadata returned by GitHub API.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GithubRelease {
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
    #[serde(default)]
    pub prerelease: bool,
}

/// Information about an available update targeted for the current platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub download_url: String,
    pub file_name: String,
    pub file_size: u64,
    pub sha256_url: Option<String>,
}

/// Reactive update state tracked in UI.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    /// Idle, no check performed yet.
    Idle,
    /// Currently querying GitHub for new releases.
    Checking,
    /// Up to date. Holds unix epoch seconds of last check.
    UpToDate { checked_at: u64 },
    /// New version available to download.
    Available(UpdateInfo),
    /// Currently downloading installer.
    Downloading {
        version: String,
        progress: f32,
        downloaded: u64,
        total: u64,
    },
    /// Verifying downloaded installer SHA-256 checksum.
    Verifying { version: String },
    /// Handing off to the standalone updater window.
    Applying { version: String },
    /// Download complete and verified, ready to restart.
    Ready {
        version: String,
        installer_path: PathBuf,
    },
    /// Error encountered during check or download.
    Failed(String),
}

// ---------------------------------------------------------------------------
// Pure logic: SemVer comparison & Asset matching
// ---------------------------------------------------------------------------

/// Parses a SemVer triple `(major, minor, patch)` from a version string (e.g. "0.1.1", "v0.1.2").
pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch_str = parts.next()?.split(['-', '+']).next()?;
    let patch = patch_str.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns true if `candidate_tag` represents a newer version than `current_version`.
pub fn is_newer(candidate_tag: &str, current_version: &str) -> bool {
    let Some(candidate) = parse_semver(candidate_tag) else {
        return false;
    };
    let Some(current) = parse_semver(current_version) else {
        return false;
    };
    candidate > current
}

/// Normalizes a Windows directory path for case-insensitive comparison.
pub fn normalize_windows_dir(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('/', r"\");
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let trimmed = stripped.trim_end_matches('\\');
    let base = if trimmed.len() == 2 && trimmed.ends_with(':') {
        format!(r"{trimmed}\")
    } else {
        trimmed.to_string()
    };
    base.to_lowercase()
}

/// Returns true when the process is running inside a Flatpak sandbox.
/// Flatpak installs are managed by Flathub / `flatpak update`, so startup auto-checks are skipped.
pub fn is_flatpak() -> bool {
    is_flatpak_env(std::env::var_os("FLATPAK_ID").as_deref())
}

/// Returns true when self-updates are disabled at compile time (`no-self-update`)
/// or managed externally by Flatpak.
pub fn is_update_disabled() -> bool {
    cfg!(feature = "no-self-update") || is_flatpak()
}

fn is_flatpak_env(flatpak_id: Option<&std::ffi::OsStr>) -> bool {
    flatpak_id.is_some_and(|v| !v.is_empty())
}

/// Returns true if the running binary appears to be a Windows portable install
/// rather than an MSI installation recorded under `HKCU\Software\Jiyue\Install`.
pub fn is_portable_install() -> bool {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let Some(exe_dir) = exe.parent() else {
            return false;
        };
        let Some(installed_dir) = read_msi_install_folder() else {
            return true;
        };
        normalize_windows_dir(exe_dir) != normalize_windows_dir(Path::new(&installed_dir))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn read_msi_install_folder() -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;

    let subkey = w!("Software\\Jiyue\\Install");
    let value_name = w!("InstallFolder");
    let mut bytes: u32 = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            value_name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        )
    };
    if status.is_err() || bytes < 2 {
        return None;
    }

    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            value_name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status.is_err() {
        return None;
    }

    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..len]);
    let trimmed = path.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Selects the best release asset matching `os` and `arch` (standard installer mode).
pub fn pick_asset<'a>(
    assets: &'a [ReleaseAsset],
    os: &str,
    arch: &str,
) -> Option<&'a ReleaseAsset> {
    pick_asset_for(assets, os, arch, false)
}

/// Selects the best release asset matching `os`, `arch`, and Windows `portable` mode.
pub fn pick_asset_for<'a>(
    assets: &'a [ReleaseAsset],
    os: &str,
    arch: &str,
    portable: bool,
) -> Option<&'a ReleaseAsset> {
    match os {
        "windows" => {
            let is_arm = arch == "aarch64" || arch == "arm64";
            let matches_arch = |lower: &str| {
                if is_arm {
                    lower.contains("arm64")
                } else {
                    lower.contains("x64") || lower.contains("x86_64")
                }
            };
            if portable
                && let Some(zip) = assets.iter().find(|a| {
                    let lower = a.name.to_lowercase();
                    lower.ends_with(".zip") && lower.contains("portable") && matches_arch(&lower)
                })
            {
                return Some(zip);
            }
            assets.iter().find(|a| {
                let lower = a.name.to_lowercase();
                lower.ends_with(".msi") && matches_arch(&lower)
            })
        }
        "macos" => {
            let is_arm = arch == "aarch64" || arch == "arm64";
            assets.iter().find(|a| {
                let lower = a.name.to_lowercase();
                lower.ends_with(".dmg")
                    && if is_arm {
                        lower.contains("aarch64") || lower.contains("arm64")
                    } else {
                        lower.contains("x64") || lower.contains("x86_64")
                    }
            })
        }
        "linux" => assets.iter().find(|a| {
            let lower = a.name.to_lowercase();
            lower.ends_with(".appimage") || lower.ends_with(".deb")
        }),
        _ => None,
    }
}

/// Finds the `SHA256SUMS` checksums asset in the release if present.
pub fn find_checksums_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        lower == "sha256sums" || lower == "sha256sum" || lower.ends_with(".sha256")
    })
}

/// Extracts the expected 64-character SHA-256 hex string for `file_name` from `SHA256SUMS` text.
pub fn parse_checksum(sha256sums_content: &str, file_name: &str) -> Option<String> {
    for line in sha256sums_content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            let hash = parts[0];
            let name = parts[1].trim_start_matches('*');
            if name.eq_ignore_ascii_case(file_name) && hash.len() == 64 {
                return Some(hash.to_lowercase());
            }
        }
    }
    None
}

/// Computes the SHA-256 hash of a local file and compares it with `expected_hex`.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<bool, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| format!("计算哈希失败: {e}"))?;
    let result = hasher.finalize();
    let actual_hex = format!("{:x}", result);
    Ok(actual_hex.eq_ignore_ascii_case(expected_hex))
}

// ---------------------------------------------------------------------------
// Network & Update Actions
// ---------------------------------------------------------------------------

/// Queries GitHub Releases API for the latest version.
#[cfg(not(feature = "no-self-update"))]
pub fn check_for_update(
    owner: &str,
    repo: &str,
    current_version: &str,
) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .user_agent(format!("Jiyue-App/{}", current_version))
        .build()
        .map_err(|e| format!("创建网络客户端失败: {e}"))?;

    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github.v3+json")
        .send()
        .map_err(|e| format!("检查更新连接失败: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        // If GitHub API rate limit is exceeded (HTTP 403 or 429), fallback to web redirection check
        if status.as_u16() == 403 || status.as_u16() == 429 {
            return check_latest_tag_via_web(owner, repo, current_version);
        }
        return Err(format!("检查更新请求失败 (HTTP {})", status));
    }

    let release: GithubRelease = resp.json().map_err(|e| format!("解析版本信息失败: {e}"))?;

    if !is_newer(&release.tag_name, current_version) {
        return Ok(None);
    }

    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let portable = is_portable_install();
    let Some(asset) = pick_asset_for(&release.assets, os, arch, portable) else {
        return Err(format!(
            "发现新版本 {}，但未找到适用于当前平台 ({}-{}) 的安装包",
            release.tag_name, os, arch
        ));
    };

    let sha256_url = find_checksums_asset(&release.assets).map(|a| a.browser_download_url.clone());
    let clean_version = release.tag_name.trim_start_matches(['v', 'V']).to_string();

    Ok(Some(UpdateInfo {
        version: clean_version,
        release_notes: release.body.unwrap_or_default(),
        published_at: release.published_at,
        download_url: asset.browser_download_url.clone(),
        file_name: asset.name.clone(),
        file_size: asset.size,
        sha256_url,
    }))
}

/// Parses raw HTML from GitHub expanded_assets into ReleaseAsset list.
pub fn parse_expanded_assets_html(
    html: &str,
    owner: &str,
    repo: &str,
    tag: &str,
) -> Vec<ReleaseAsset> {
    let mut assets = Vec::new();
    let prefix = format!("/{owner}/{repo}/releases/download/{tag}/");
    for part in html.split('"') {
        if let Some(rest) = part.strip_prefix(&prefix) {
            let file_name = rest.split(['?', '#', '/', '&']).next().unwrap_or("").trim();
            if !file_name.is_empty() && !assets.iter().any(|a: &ReleaseAsset| a.name == file_name) {
                let download_url = format!("https://github.com{prefix}{file_name}");
                assets.push(ReleaseAsset {
                    name: file_name.to_string(),
                    browser_download_url: download_url,
                    size: 0,
                });
            }
        }
    }
    assets
}

/// Fallback update check querying GitHub Releases Web endpoint (bypasses GitHub REST API 60 req/hr rate limit).
#[cfg(not(feature = "no-self-update"))]
pub fn check_latest_tag_via_web(
    owner: &str,
    repo: &str,
    current_version: &str,
) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("Jiyue-App/{}", current_version))
        .build()
        .map_err(|e| format!("创建网络客户端失败: {e}"))?;

    let url = format!("https://github.com/{owner}/{repo}/releases/latest");
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("检查更新连接失败: {e}"))?;

    let status = resp.status();
    if status.is_redirection()
        && let Some(loc) = resp.headers().get("Location").and_then(|v| v.to_str().ok())
        && let Some(tag) = loc.split("/tag/").nth(1)
    {
        let tag = tag.trim_matches('/');
        if !is_newer(tag, current_version) {
            return Ok(None);
        }

        let clean_version = tag.trim_start_matches(['v', 'V']).to_string();
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;

        // Try querying expanded_assets to get exact assets list bypassing API limit
        let expanded_url =
            format!("https://github.com/{owner}/{repo}/releases/expanded_assets/{tag}");
        let client_follow = reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(format!("Jiyue-App/{}", current_version))
            .build()
            .map_err(|e| format!("创建网络客户端失败: {e}"))?;

        let assets = if let Ok(exp_resp) = client_follow.get(&expanded_url).send()
            && exp_resp.status().is_success()
            && let Ok(html) = exp_resp.text()
        {
            parse_expanded_assets_html(&html, owner, repo, tag)
        } else {
            Vec::new()
        };

        let portable = is_portable_install();
        let (download_url, file_name, mut file_size, sha256_url) = if let Some(asset) =
            pick_asset_for(&assets, os, arch, portable)
        {
            let sha256_url = find_checksums_asset(&assets).map(|a| a.browser_download_url.clone());
            (
                asset.browser_download_url.clone(),
                asset.name.clone(),
                asset.size,
                sha256_url,
            )
        } else {
            let (file_name, _) = default_asset_name_for_mode(os, arch, &clean_version, portable);
            let download_url =
                format!("https://github.com/{owner}/{repo}/releases/download/{tag}/{file_name}");
            let sha256_url = Some(format!(
                "https://github.com/{owner}/{repo}/releases/download/{tag}/SHA256SUMS"
            ));
            (download_url, file_name, 0, sha256_url)
        };

        // If file_size is 0, probe via a fast HEAD request to get real Content-Length
        if file_size == 0
            && let Ok(head_resp) = client_follow.head(&download_url).send()
            && let Some(len) = head_resp.content_length()
        {
            file_size = len;
        }

        return Ok(Some(UpdateInfo {
            version: clean_version,
            release_notes: format!(
                "请前往 https://github.com/{owner}/{repo}/releases/tag/{tag} 查看更新日志。"
            ),
            published_at: None,
            download_url,
            file_name,
            file_size,
            sha256_url,
        }));
    }

    Err(format!(
        "GitHub API 访问频次受限 (HTTP 403 Rate Limit)，且网页备用检查失败 (HTTP {})",
        status
    ))
}

/// Default asset filename and package format for a target platform (installer mode).
pub fn default_asset_name_for(os: &str, arch: &str, version: &str) -> (String, &'static str) {
    default_asset_name_for_mode(os, arch, version, false)
}

/// Default asset filename and package format for a target platform and Windows `portable` mode.
pub fn default_asset_name_for_mode(
    os: &str,
    arch: &str,
    version: &str,
    portable: bool,
) -> (String, &'static str) {
    match (os, arch) {
        ("windows", "x86_64") if portable => (format!("Jiyue-{version}-x64-portable.zip"), "zip"),
        ("windows", "aarch64") if portable => {
            (format!("Jiyue-{version}-arm64-portable.zip"), "zip")
        }
        ("windows", "x86_64") => (format!("Jiyue-{version}-x64.msi"), "msi"),
        ("windows", "aarch64") => (format!("Jiyue-{version}-arm64.msi"), "msi"),
        ("macos", "aarch64") => (format!("Jiyue_{version}_aarch64.dmg"), "dmg"),
        ("macos", "x86_64") => (format!("Jiyue_{version}_x64.dmg"), "dmg"),
        ("linux", "x86_64") => (format!("jiyue_{version}_x86_64.AppImage"), "appimage"),
        ("linux", "aarch64") => (format!("jiyue_{version}_aarch64.AppImage"), "appimage"),
        _ => (format!("Jiyue-{version}-{os}-{arch}.zip"), "zip"),
    }
}

/// Returns the local cache folder where update installers are saved.
pub fn update_cache_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("Jiyue")
                .join("cache")
                .join("updates");
        }
    }
    std::env::temp_dir().join("jiyue-updates")
}

/// Stream progress update emitted while downloading and verifying an installer.
#[cfg(not(feature = "no-self-update"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadProgress {
    pub verifying: bool,
    pub progress: f32,
    pub downloaded: u64,
    pub total: u64,
}

/// Outcome of a cancellable installer download.
#[cfg(not(feature = "no-self-update"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadOutcome {
    Ready(PathBuf),
    Cancelled,
}

/// Downloads the installer described by `info` into `cache_dir`, streaming progress via callback.
#[cfg(not(feature = "no-self-update"))]
#[allow(dead_code)]
pub fn download_installer<F>(info: &UpdateInfo, progress: F) -> Result<PathBuf, String>
where
    F: Fn(DownloadProgress),
{
    let cancel = AtomicBool::new(false);
    match download_installer_cancellable(info, &cancel, progress)? {
        DownloadOutcome::Ready(path) => Ok(path),
        DownloadOutcome::Cancelled => Err("download cancelled".to_string()),
    }
}

/// Downloads the installer with HTTP `Range` resume support and cooperative cancellation.
///
/// Cancelling leaves the partial `.part` file on disk so a subsequent attempt resumes cleanly.
#[cfg(not(feature = "no-self-update"))]
pub fn download_installer_cancellable<F>(
    info: &UpdateInfo,
    cancel: &AtomicBool,
    progress: F,
) -> Result<DownloadOutcome, String>
where
    F: Fn(DownloadProgress),
{
    let cache_dir = update_cache_dir();
    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("创建更新目录失败: {e}"))?;

    let final_path = cache_dir.join(&info.file_name);
    let part_path = cache_dir.join(format!("{}.part", info.file_name));

    if cancel.load(Ordering::Relaxed) {
        return Ok(DownloadOutcome::Cancelled);
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("Jiyue-App/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("创建下载客户端失败: {e}"))?;

    // Download checksums if available
    let expected_hash = if let Some(sums_url) = &info.sha256_url {
        match client.get(sums_url).send() {
            Ok(resp) if resp.status().is_success() => {
                let content = resp.text().unwrap_or_default();
                parse_checksum(&content, &info.file_name)
            }
            _ => None,
        }
    } else {
        None
    };

    if cancel.load(Ordering::Relaxed) {
        return Ok(DownloadOutcome::Cancelled);
    }

    // If file already exists and passes checksum, reuse it directly!
    if final_path.exists()
        && let Some(ref hash) = expected_hash
        && let Ok(true) = verify_file_sha256(&final_path, hash)
    {
        progress(DownloadProgress {
            verifying: false,
            progress: 1.0,
            downloaded: info.file_size,
            total: info.file_size,
        });
        return Ok(DownloadOutcome::Ready(final_path));
    }

    let existing_len = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
    let want_resume = existing_len > 0 && (info.file_size == 0 || existing_len < info.file_size);

    let mut resp = if want_resume {
        client
            .get(&info.download_url)
            .header("Range", format!("bytes={existing_len}-"))
            .send()
            .map_err(|e| format!("下载安装包失败: {e}"))?
    } else {
        client
            .get(&info.download_url)
            .send()
            .map_err(|e| format!("download request failed: {e}"))?
    };

    if resp.status().as_u16() == 416 {
        let _ = std::fs::remove_file(&part_path);
        resp = client
            .get(&info.download_url)
            .send()
            .map_err(|e| format!("download retry failed: {e}"))?;
    }

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("下载请求失败 (HTTP {status})"));
    }

    let resumed = want_resume && status.as_u16() == 206;
    let (mut file, mut downloaded, total_size) = if resumed {
        let f = std::fs::OpenOptions::new()
            .append(true)
            .open(&part_path)
            .map_err(|e| format!("open partial file failed: {e}"))?;
        let total = resp
            .content_length()
            .map(|rem| existing_len + rem)
            .unwrap_or(info.file_size);
        (f, existing_len, total)
    } else {
        let f = std::fs::File::create(&part_path).map_err(|e| format!("创建临时文件失败: {e}"))?;
        let total = resp.content_length().unwrap_or(info.file_size);
        (f, 0u64, total)
    };

    use std::io::{Read, Write};
    let mut buffer = [0u8; 16384]; // 16KB buffer

    if resumed && total_size > 0 {
        progress(DownloadProgress {
            verifying: false,
            progress: (downloaded as f32 / total_size as f32).clamp(0.0, 1.0),
            downloaded,
            total: total_size,
        });
    }

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = file.flush();
            return Ok(DownloadOutcome::Cancelled);
        }
        let n = resp
            .read(&mut buffer)
            .map_err(|e| format!("读取下载数据失败: {e}"))?;
        if cancel.load(Ordering::Relaxed) {
            let _ = file.flush();
            return Ok(DownloadOutcome::Cancelled);
        }
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])
            .map_err(|e| format!("写入文件失败: {e}"))?;
        downloaded += n as u64;
        let p = if total_size > 0 {
            (downloaded as f32 / total_size as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        progress(DownloadProgress {
            verifying: false,
            progress: p,
            downloaded,
            total: total_size,
        });
    }

    file.sync_all().map_err(|e| format!("同步文件失败: {e}"))?;
    drop(file);

    if cancel.load(Ordering::Relaxed) {
        return Ok(DownloadOutcome::Cancelled);
    }

    // Verify hash if available
    if let Some(ref hash) = expected_hash {
        progress(DownloadProgress {
            verifying: true,
            progress: 1.0,
            downloaded,
            total: total_size,
        });
        let valid =
            verify_file_sha256(&part_path, hash).map_err(|e| format!("校验哈希错误: {e}"))?;
        if !valid {
            let _ = std::fs::remove_file(&part_path);
            return Err("下载文件的 SHA-256 哈希校验不通过，可能文件已损坏或不完整".to_string());
        }
    }

    // Rename part file to final destination
    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }
    std::fs::rename(&part_path, &final_path).map_err(|e| format!("保存最终文件失败: {e}"))?;

    Ok(DownloadOutcome::Ready(final_path))
}

/// Formats raw GitHub Markdown release notes into clean, readable plain text.
pub fn format_release_notes_plain(md: &str) -> String {
    let mut out = Vec::new();
    let mut prev_blank = true;

    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if !prev_blank {
                out.push(String::new());
                prev_blank = true;
            }
            continue;
        }

        // Skip horizontal rules and top-level version heading (`## [0.3.4] ...`).
        if trimmed == "---" || trimmed == "***" || trimmed.starts_with("## [") {
            continue;
        }

        let cleaned = if let Some(rest) = trimmed.strip_prefix("### ") {
            format!("【{}】", strip_inline_md(rest.trim()))
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            format!("【{}】", strip_inline_md(rest.trim()))
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            strip_inline_md(rest.trim())
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            format!("• {}", strip_inline_md(rest.trim()))
        } else {
            strip_inline_md(trimmed)
        };

        if !cleaned.is_empty() {
            out.push(cleaned);
            prev_blank = false;
        }
    }

    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

fn strip_inline_md(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

/// Arguments parsed for the standalone GPUI updater helper window (`--apply-update`).
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdaterArgs {
    pub demo: bool,
    pub wait_pid: Option<u32>,
    pub installer: PathBuf,
    pub target_exe: PathBuf,
    pub from_version: String,
    pub to_version: String,
    pub ready_file: Option<PathBuf>,
    pub log_path: PathBuf,
}

/// Installation stage emitted by the standalone updater backend.
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallStage {
    WaitingParent,
    Extracting,
    CopyingFiles,
    RollingBack,
    InstallingMsi,
    OpeningDmg,
    PreparingLinux,
}

/// Live progress event emitted by [`run_install_step`].
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstallProgress {
    pub stage: InstallStage,
    pub fraction: Option<f32>,
    pub done: usize,
    pub total: usize,
}

/// Final outcome returned by [`run_install_step`].
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    RelaunchTarget(PathBuf),
    ManualMacDmg,
}

/// Parses `--apply-update` or `--apply-update-demo` flags from CLI arguments.
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
pub fn parse_updater_args(args: &[String]) -> Option<UpdaterArgs> {
    let demo = args.iter().any(|a| a == "--apply-update-demo");
    let apply = args.iter().any(|a| a == "--apply-update");
    if !demo && !apply {
        return None;
    }

    let mut wait_pid: Option<u32> = None;
    let mut installer: Option<PathBuf> = None;
    let mut target_exe: Option<PathBuf> = None;
    let mut from_version = env!("CARGO_PKG_VERSION").to_string();
    let mut to_version: Option<String> = None;
    let mut ready_file: Option<PathBuf> = None;
    let mut log_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--wait-pid" if i + 1 < args.len() => {
                wait_pid = args[i + 1].parse::<u32>().ok();
                i += 2;
                continue;
            }
            "--installer" if i + 1 < args.len() => {
                installer = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
            "--target-exe" if i + 1 < args.len() => {
                target_exe = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
            "--from-version" if i + 1 < args.len() => {
                from_version = args[i + 1].clone();
                i += 2;
                continue;
            }
            "--to-version" if i + 1 < args.len() => {
                to_version = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
            "--ready-file" if i + 1 < args.len() => {
                ready_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
            "--log-path" if i + 1 < args.len() => {
                log_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }

    let default_log = update_cache_dir().join("update.log");
    if demo {
        return Some(UpdaterArgs {
            demo: true,
            wait_pid: None,
            installer: PathBuf::new(),
            target_exe: std::env::current_exe().unwrap_or_default(),
            from_version,
            to_version: to_version.unwrap_or_else(|| "0.6.5".to_string()),
            ready_file,
            log_path: log_path.unwrap_or(default_log),
        });
    }

    Some(UpdaterArgs {
        demo: false,
        wait_pid,
        installer: installer?,
        target_exe: target_exe?,
        from_version,
        to_version: to_version.unwrap_or_default(),
        ready_file,
        log_path: log_path.unwrap_or(default_log),
    })
}

/// Parses `--updated-from <version>` passed when relaunching after a successful update.
pub fn parse_updated_from(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == "--updated-from" {
            let v = args[i + 1].trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
            return None;
        }
        i += 1;
    }
    None
}

/// Path of the temporary self-copied updater executable inside `update_cache_dir`.
pub fn updater_helper_path() -> PathBuf {
    updater_helper_path_in(&update_cache_dir())
}

fn updater_helper_path_in(cache_dir: &Path) -> PathBuf {
    cache_dir.join(if cfg!(windows) {
        "jiyue-updater.exe"
    } else {
        "jiyue-updater"
    })
}

const STALE_INSTALLER_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// Resolves the real binary or AppImage file to replace on self-update.
///
/// On Linux AppImage runs, `current_exe()` points inside the ephemeral `/tmp/.mount_*` FUSE tree;
/// prefer the `APPIMAGE` environment variable so the updater replaces the actual `.AppImage` file.
pub fn resolve_self_update_target(current_exe: PathBuf, appimage_env: Option<OsString>) -> PathBuf {
    if let Some(appimage) = appimage_env
        && !appimage.is_empty()
    {
        return PathBuf::from(appimage);
    }
    current_exe
}

/// Silently removes leftover helper binaries, ready-flag files, and stale installer packages.
pub fn cleanup_updater_artifacts(remove_installers: bool) {
    cleanup_updater_artifacts_in(
        &update_cache_dir(),
        remove_installers,
        STALE_INSTALLER_MAX_AGE,
    );
}

fn is_installer_cache_file(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    [".msi", ".zip", ".dmg", ".appimage", ".deb", ".part"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn cleanup_updater_artifacts_in(cache_dir: &Path, remove_installers: bool, max_age: Duration) {
    let _ = std::fs::remove_file(updater_helper_path_in(cache_dir));
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with("updater-ready-") && s.ends_with(".flag") {
            let _ = std::fs::remove_file(entry.path());
            continue;
        }
        if is_installer_cache_file(&s) {
            let stale = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age >= max_age);
            if remove_installers || stale {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Extracts a ZIP archive into `dst_dir` using pure Rust `zip`, reporting per-file progress and
/// rejecting entries with unsafe traversal paths (Zip Slip).
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
pub fn extract_zip_with_progress<F>(
    zip_path: &Path,
    dst_dir: &Path,
    mut on_entry: F,
) -> Result<usize, String>
where
    F: FnMut(usize, usize),
{
    let file = std::fs::File::open(zip_path).map_err(|e| format!("open zip failed: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("read zip failed: {e}"))?;
    std::fs::create_dir_all(dst_dir).map_err(|e| format!("create extract dir failed: {e}"))?;

    let mut total = 0usize;
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("read zip entry #{idx} failed: {e}"))?;
        if entry.enclosed_name().is_none() {
            return Err(format!("unsafe zip entry path: {}", entry.name()));
        }
        if !entry.is_dir() {
            total += 1;
        }
    }

    let mut done = 0usize;
    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("read zip entry #{idx} failed: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!("unsafe zip entry path: {}", entry.name()));
        };
        let out_path = dst_dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("create extracted dir failed: {e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create parent dir failed: {e}"))?;
        }
        let mut out_file =
            std::fs::File::create(&out_path).map_err(|e| format!("create file failed: {e}"))?;
        std::io::copy(&mut entry, &mut out_file)
            .map_err(|e| format!("extract file failed: {e}"))?;
        done += 1;
        on_entry(done, total);
    }
    Ok(done)
}

fn collect_relative_files(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("read_dir failed: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read_dir entry failed: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_relative_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("strip_prefix failed: {e}"))?;
            out.push(rel.to_path_buf());
        }
    }
    Ok(())
}

/// Recursively copies every file from `src_dir` into `dst_dir` with retry, backup/rollback,
/// and per-file progress callbacks.
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
pub fn copy_dir_recursive_with_progress<F>(
    src_dir: &Path,
    dst_dir: &Path,
    on_file: F,
) -> Result<usize, String>
where
    F: FnMut(usize, usize),
{
    copy_dir_with_rollback_and_progress(src_dir, dst_dir, on_file, || {})
}

/// Same as [`copy_dir_recursive_with_progress`], additionally notifying `on_rollback` before
/// restoring backed-up files when a copy step fails partway through.
#[cfg_attr(feature = "no-self-update", allow(dead_code))]
pub fn copy_dir_with_rollback_and_progress<F, R>(
    src_dir: &Path,
    dst_dir: &Path,
    mut on_file: F,
    mut on_rollback: R,
) -> Result<usize, String>
where
    F: FnMut(usize, usize),
    R: FnMut(),
{
    static BACKUP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    let mut files = Vec::new();
    collect_relative_files(src_dir, src_dir, &mut files)?;
    files.sort();
    let total = files.len();

    let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
    let backup_dir =
        std::env::temp_dir().join(format!("jiyue-backup-{}-{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&backup_dir);
    let mut overwritten: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut created: Vec<PathBuf> = Vec::new();

    for (idx, rel) in files.iter().enumerate() {
        let src = src_dir.join(rel);
        let dst = dst_dir.join(rel);
        if let Some(parent) = dst.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            rollback_files(&overwritten, &created, &mut on_rollback);
            let _ = std::fs::remove_dir_all(&backup_dir);
            return Err(format!("create_dir_all failed: {e}"));
        }
        if dst.is_file() {
            let bak = backup_dir.join(rel);
            if let Some(bp) = bak.parent() {
                let _ = std::fs::create_dir_all(bp);
            }
            if let Err(e) = std::fs::copy(&dst, &bak) {
                rollback_files(&overwritten, &created, &mut on_rollback);
                let _ = std::fs::remove_dir_all(&backup_dir);
                return Err(format!("backup {} failed: {e}", rel.display()));
            }
            overwritten.push((bak, dst.clone()));
        } else if !dst.exists() {
            created.push(dst.clone());
        }

        let tmp = dst.with_extension("jiyue-tmp");
        let mut ok = false;
        let mut last_err = String::new();
        for _ in 0..12 {
            let copy_res = std::fs::copy(&src, &tmp).and_then(|_| std::fs::rename(&tmp, &dst));
            match copy_res {
                Ok(_) => {
                    ok = true;
                    break;
                }
                Err(_) => {
                    let _ = std::fs::remove_file(&tmp);
                    match std::fs::copy(&src, &dst) {
                        Ok(_) => {
                            ok = true;
                            break;
                        }
                        Err(e) => {
                            last_err = e.to_string();
                            std::thread::sleep(std::time::Duration::from_millis(250));
                        }
                    }
                }
            }
        }
        if !ok {
            rollback_files(&overwritten, &created, &mut on_rollback);
            let _ = std::fs::remove_dir_all(&backup_dir);
            return Err(format!("copy {} failed: {last_err}", rel.display()));
        }
        on_file(idx + 1, total);
    }
    let _ = std::fs::remove_dir_all(&backup_dir);
    Ok(total)
}

fn rollback_files(
    overwritten: &[(PathBuf, PathBuf)],
    created: &[PathBuf],
    on_rollback: &mut impl FnMut(),
) {
    if overwritten.is_empty() && created.is_empty() {
        return;
    }
    on_rollback();
    for path in created.iter().rev() {
        let _ = std::fs::remove_file(path);
    }
    for (bak, dst) in overwritten.iter().rev() {
        if dst.is_file() || !dst.exists() {
            let _ = std::fs::copy(bak, dst);
        }
    }
}

#[cfg(not(feature = "no-self-update"))]
fn append_update_log(log_path: &Path, line: &str) {
    use std::io::Write;
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// Executes the platform-native installation steps while reporting live progress to the updater UI.
#[cfg(not(feature = "no-self-update"))]
pub fn run_install_step<F>(args: &UpdaterArgs, mut report: F) -> Result<InstallOutcome, String>
where
    F: FnMut(InstallProgress),
{
    report(InstallProgress {
        stage: InstallStage::WaitingParent,
        fraction: Some(0.12),
        done: 0,
        total: 0,
    });
    if let Some(pid) = args.wait_pid {
        crate::vaults::wait_for_parent_exit(pid, Duration::from_secs(15));
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let is_zip = args
            .installer
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));

        if is_zip {
            let target_dir = args
                .target_exe
                .parent()
                .ok_or_else(|| "cannot determine target directory".to_string())?;
            let tmp_dir = std::env::temp_dir().join(format!("jiyue-update-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp_dir);

            report(InstallProgress {
                stage: InstallStage::Extracting,
                fraction: Some(0.15),
                done: 0,
                total: 0,
            });
            let extract_res =
                extract_zip_with_progress(&args.installer, &tmp_dir, |done, total| {
                    let ratio = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        1.0
                    };
                    report(InstallProgress {
                        stage: InstallStage::Extracting,
                        fraction: Some(0.15 + 0.30 * ratio),
                        done,
                        total,
                    });
                });
            if let Err(err) = extract_res {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                append_update_log(&args.log_path, &err);
                return Err(err);
            }

            let report_cell = std::cell::RefCell::new(report);
            let copy_res = copy_dir_with_rollback_and_progress(
                &tmp_dir,
                target_dir,
                |done, total| {
                    let ratio = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        1.0
                    };
                    (report_cell.borrow_mut())(InstallProgress {
                        stage: InstallStage::CopyingFiles,
                        fraction: Some(0.45 + 0.48 * ratio),
                        done,
                        total,
                    });
                },
                || {
                    (report_cell.borrow_mut())(InstallProgress {
                        stage: InstallStage::RollingBack,
                        fraction: None,
                        done: 0,
                        total: 0,
                    });
                },
            );
            let _ = std::fs::remove_dir_all(&tmp_dir);
            if let Err(err) = copy_res {
                append_update_log(&args.log_path, &err);
                return Err(err);
            }
            return Ok(InstallOutcome::RelaunchTarget(args.target_exe.clone()));
        }

        report(InstallProgress {
            stage: InstallStage::InstallingMsi,
            fraction: None,
            done: 0,
            total: 0,
        });
        let status = std::process::Command::new("msiexec.exe")
            .arg("/i")
            .arg(&args.installer)
            .arg("/qn")
            .arg("/norestart")
            .arg("/l*v")
            .arg(&args.log_path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| {
                let msg = format!("msiexec spawn failed: {e}");
                append_update_log(&args.log_path, &msg);
                msg
            })?;
        let code = status.code().unwrap_or(-1);
        if code != 0 && code != 3010 {
            let msg = format!("msiexec exit code: {code}");
            append_update_log(&args.log_path, &msg);
            return Err(msg);
        }
        let mut target = args.target_exe.clone();
        if !target.exists()
            && let Some(dir) = read_msi_install_folder()
        {
            let candidate = Path::new(&dir).join("jiyue.exe");
            if candidate.exists() {
                target = candidate;
            }
        }
        Ok(InstallOutcome::RelaunchTarget(target))
    }

    #[cfg(target_os = "macos")]
    {
        report(InstallProgress {
            stage: InstallStage::OpeningDmg,
            fraction: Some(0.7),
            done: 0,
            total: 0,
        });
        std::process::Command::new("open")
            .arg(&args.installer)
            .spawn()
            .map_err(|e| {
                let msg = format!("打开安装镜像失败: {e}");
                append_update_log(&args.log_path, &msg);
                msg
            })?;
        Ok(InstallOutcome::ManualMacDmg)
    }

    #[cfg(target_os = "linux")]
    {
        report(InstallProgress {
            stage: InstallStage::PreparingLinux,
            fraction: Some(0.6),
            done: 0,
            total: 0,
        });
        if args.installer.extension().and_then(|s| s.to_str()) == Some("AppImage") {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&args.installer)
                    .map_err(|e| e.to_string())?
                    .permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(&args.installer, perms);
            }
            if args.target_exe.exists() && std::fs::copy(&args.installer, &args.target_exe).is_ok()
            {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(meta) = std::fs::metadata(&args.target_exe) {
                        let mut perms = meta.permissions();
                        perms.set_mode(0o755);
                        let _ = std::fs::set_permissions(&args.target_exe, perms);
                    }
                }
                return Ok(InstallOutcome::RelaunchTarget(args.target_exe.clone()));
            }
            return Ok(InstallOutcome::RelaunchTarget(args.installer.clone()));
        }
        Err(format!(
            "安装包已下载至 {}，请在终端中使用包管理器安装",
            args.installer.display()
        ))
    }
}

/// Launches the updated executable and passes `--updated-from` so the new window shows a toast.
#[cfg(not(feature = "no-self-update"))]
pub fn relaunch_target(target_exe: &Path, from_version: &str) -> Result<(), String> {
    let mut cmd = std::process::Command::new(target_exe);
    if let Some(dir) = target_exe.parent() {
        cmd.current_dir(dir);
    }
    if !from_version.trim().is_empty() {
        cmd.arg("--updated-from").arg(from_version.trim());
    }
    cmd.spawn().map_err(|e| format!("启动新版本失败: {e}"))?;
    Ok(())
}

/// Copies the current binary to a temporary updater helper, waits until its native progress window
/// is ready, then releases the single-instance lock and exits gracefully.
#[cfg(not(feature = "no-self-update"))]
pub fn apply_update_and_restart(installer_path: &Path, to_version: &str) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let target_exe = resolve_self_update_target(
        current_exe.clone(),
        cfg!(target_os = "linux")
            .then(|| std::env::var_os("APPIMAGE"))
            .flatten(),
    );
    if cfg!(windows) {
        let _ = target_exe
            .parent()
            .ok_or_else(|| "无法确定当前程序所在目录".to_string())?;
    }
    let pid = std::process::id();
    let cache_dir = update_cache_dir();
    let _ = std::fs::create_dir_all(&cache_dir);
    let helper_exe = updater_helper_path_in(&cache_dir);
    let _ = std::fs::remove_file(&helper_exe);
    std::fs::copy(&current_exe, &helper_exe)
        .map_err(|e| format!("copy updater helper failed: {e}"))?;

    let ready_file = cache_dir.join(format!("updater-ready-{pid}.flag"));
    let _ = std::fs::remove_file(&ready_file);
    let log_path = cache_dir.join("update.log");

    let mut cmd = std::process::Command::new(&helper_exe);
    cmd.arg("--apply-update")
        .arg("--wait-pid")
        .arg(pid.to_string())
        .arg("--installer")
        .arg(installer_path)
        .arg("--target-exe")
        .arg(&target_exe)
        .arg("--from-version")
        .arg(env!("CARGO_PKG_VERSION"))
        .arg("--to-version")
        .arg(to_version)
        .arg("--ready-file")
        .arg(&ready_file)
        .arg("--log-path")
        .arg(&log_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    cmd.spawn()
        .map_err(|e| format!("启动静默升级进程失败: {e}"))?;

    let deadline = std::time::Instant::now() + Duration::from_millis(1500);
    while std::time::Instant::now() < deadline {
        if ready_file.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    crate::single_instance::remove_lock_for_pid(
        &crate::single_instance::default_lock_path(),
        pid,
        None,
    );
    std::process::exit(0);
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("v0.1.2"), Some((0, 1, 2)));
        assert_eq!(parse_semver("v1.20.3-beta"), Some((1, 20, 3)));
        assert_eq!(parse_semver("invalid"), None);

        assert!(is_newer("v0.1.2", "0.1.1"));
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.1.1", "0.1.1"));
        assert!(!is_newer("v0.1.0", "0.1.1"));
    }

    #[test]
    fn asset_picking_by_os_and_arch() {
        let assets = vec![
            ReleaseAsset {
                name: "Jiyue-0.1.2-x64-zh-CN.msi".into(),
                browser_download_url: "https://example.com/win-x64.msi".into(),
                size: 15_000_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.1.2-arm64-zh-CN.msi".into(),
                browser_download_url: "https://example.com/win-arm64.msi".into(),
                size: 14_000_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.1.2-aarch64.dmg".into(),
                browser_download_url: "https://example.com/mac-arm.dmg".into(),
                size: 20_000_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.1.2-x86_64.AppImage".into(),
                browser_download_url: "https://example.com/linux.AppImage".into(),
                size: 25_000_000,
            },
            ReleaseAsset {
                name: "SHA256SUMS".into(),
                browser_download_url: "https://example.com/SHA256SUMS".into(),
                size: 512,
            },
        ];

        let win_x64 = pick_asset(&assets, "windows", "x86_64");
        assert_eq!(
            win_x64.map(|a| a.name.as_str()),
            Some("Jiyue-0.1.2-x64-zh-CN.msi")
        );

        let win_arm = pick_asset(&assets, "windows", "aarch64");
        assert_eq!(
            win_arm.map(|a| a.name.as_str()),
            Some("Jiyue-0.1.2-arm64-zh-CN.msi")
        );

        let mac = pick_asset(&assets, "macos", "aarch64");
        assert_eq!(
            mac.map(|a| a.name.as_str()),
            Some("Jiyue-0.1.2-aarch64.dmg")
        );

        let linux = pick_asset(&assets, "linux", "x86_64");
        assert_eq!(
            linux.map(|a| a.name.as_str()),
            Some("Jiyue-0.1.2-x86_64.AppImage")
        );

        let sums = find_checksums_asset(&assets);
        assert_eq!(sums.map(|a| a.name.as_str()), Some("SHA256SUMS"));
    }

    #[test]
    fn windows_dir_normalization_handles_prefix_case_and_trailing_slash() {
        assert_eq!(
            normalize_windows_dir(Path::new(r"\\?\D:\Apps\Jiyue\")),
            r"d:\apps\jiyue"
        );
        assert_eq!(
            normalize_windows_dir(Path::new(r"D:/Apps/Jiyue")),
            r"d:\apps\jiyue"
        );
        assert_eq!(normalize_windows_dir(Path::new(r"D:\")), r"d:\");
    }

    #[test]
    fn portable_asset_picking_and_fallback() {
        let with_zip = vec![
            ReleaseAsset {
                name: "Jiyue-0.5.0-x64.msi".into(),
                browser_download_url: "https://example.com/win-x64.msi".into(),
                size: 15_000_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.5.0-x64-portable.zip".into(),
                browser_download_url: "https://example.com/win-x64-portable.zip".into(),
                size: 14_000_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.5.0-arm64.msi".into(),
                browser_download_url: "https://example.com/win-arm64.msi".into(),
                size: 14_500_000,
            },
            ReleaseAsset {
                name: "Jiyue-0.5.0-arm64-portable.zip".into(),
                browser_download_url: "https://example.com/win-arm64-portable.zip".into(),
                size: 13_500_000,
            },
        ];

        assert_eq!(
            pick_asset_for(&with_zip, "windows", "x86_64", true).map(|a| a.name.as_str()),
            Some("Jiyue-0.5.0-x64-portable.zip")
        );
        assert_eq!(
            pick_asset_for(&with_zip, "windows", "aarch64", true).map(|a| a.name.as_str()),
            Some("Jiyue-0.5.0-arm64-portable.zip")
        );
        assert_eq!(
            pick_asset_for(&with_zip, "windows", "x86_64", false).map(|a| a.name.as_str()),
            Some("Jiyue-0.5.0-x64.msi")
        );

        let msi_only = vec![with_zip[0].clone()];
        assert_eq!(
            pick_asset_for(&msi_only, "windows", "x86_64", true).map(|a| a.name.as_str()),
            Some("Jiyue-0.5.0-x64.msi")
        );
    }

    #[test]
    fn default_asset_name_respects_portable_mode() {
        assert_eq!(
            default_asset_name_for_mode("windows", "x86_64", "0.5.0", false),
            ("Jiyue-0.5.0-x64.msi".into(), "msi")
        );
        assert_eq!(
            default_asset_name_for_mode("windows", "x86_64", "0.5.0", true),
            ("Jiyue-0.5.0-x64-portable.zip".into(), "zip")
        );
        assert_eq!(
            default_asset_name_for_mode("windows", "aarch64", "0.5.0", true),
            ("Jiyue-0.5.0-arm64-portable.zip".into(), "zip")
        );
    }

    #[test]
    fn parse_checksums_content() {
        let content = r#"
# Release checksums
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  Jiyue-0.1.2-x64-zh-CN.msi
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *Jiyue-0.1.2-aarch64.dmg
"#;
        assert_eq!(
            parse_checksum(content, "Jiyue-0.1.2-x64-zh-CN.msi"),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into())
        );
        assert_eq!(
            parse_checksum(content, "Jiyue-0.1.2-aarch64.dmg"),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into())
        );
        assert_eq!(parse_checksum(content, "nonexistent.file"), None);
    }

    #[test]
    fn parse_expanded_assets_html_extracts_links() {
        let html = r#"
            <a href="/limitcool/jiyue/releases/download/v0.3.0/Jiyue-0.3.0-x64.msi">x64</a>
            <a href="/limitcool/jiyue/releases/download/v0.3.0/Jiyue-0.3.0-arm64.msi">arm64</a>
            <a href="/limitcool/jiyue/releases/download/v0.3.0/SHA256SUMS">sums</a>
        "#;
        let assets = parse_expanded_assets_html(html, "limitcool", "jiyue", "v0.3.0");
        assert_eq!(assets.len(), 3);
        assert_eq!(assets[0].name, "Jiyue-0.3.0-x64.msi");
        assert_eq!(
            assets[0].browser_download_url,
            "https://github.com/limitcool/jiyue/releases/download/v0.3.0/Jiyue-0.3.0-x64.msi"
        );
        assert_eq!(assets[1].name, "Jiyue-0.3.0-arm64.msi");
        assert_eq!(assets[2].name, "SHA256SUMS");
    }

    #[test]
    fn release_notes_plain_cleans_markdown_syntax() {
        let raw = "\
## [0.3.4] - 2026-11-15
### 新增与优化
- **桌面端**: 使用 `controls.rs` 统一控件


---
* 修复签名不一致问题";
        let cleaned = format_release_notes_plain(raw);
        assert_eq!(
            cleaned,
            "【新增与优化】\n• 桌面端: 使用 controls.rs 统一控件\n\n• 修复签名不一致问题"
        );
    }

    #[cfg(not(feature = "no-self-update"))]
    #[test]
    #[ignore]
    fn online_check_with_rate_limit_fallback() {
        // Even when GitHub REST API returns 403 rate limit, web fallback succeeds and finds current version is up to date
        let res = check_for_update("limitcool", "jiyue", env!("CARGO_PKG_VERSION"));
        assert!(matches!(res, Ok(None)), "Got result: {:?}", res);
    }

    #[cfg(not(feature = "no-self-update"))]
    #[test]
    #[ignore]
    fn online_check_finds_update_and_resolves_asset() {
        let res = check_for_update("limitcool", "jiyue", "0.2.0").expect("check update");
        let info = res.expect("found update info");
        assert_eq!(info.version, "0.3.0");
        assert!(
            info.file_size > 0,
            "file_size must be probed from HEAD or API"
        );
        assert!(
            info.download_url.contains("Jiyue-0.3.0"),
            "url: {}",
            info.download_url
        );
        assert!(
            !info.download_url.contains("-setup"),
            "must not contain -setup"
        );
    }

    #[test]
    fn parse_updater_args_handles_real_demo_and_invalid() {
        let demo = parse_updater_args(&[
            "--apply-update-demo".into(),
            "--to-version".into(),
            "0.9.0".into(),
        ])
        .expect("demo args");
        assert!(demo.demo);
        assert_eq!(demo.to_version, "0.9.0");

        let real = parse_updater_args(&[
            "--apply-update".into(),
            "--wait-pid".into(),
            "4242".into(),
            "--installer".into(),
            "/tmp/jiyue.zip".into(),
            "--target-exe".into(),
            "/opt/jiyue".into(),
            "--from-version".into(),
            "0.6.4".into(),
            "--to-version".into(),
            "0.6.5".into(),
            "--ready-file".into(),
            "/tmp/ready.flag".into(),
            "--log-path".into(),
            "/tmp/update.log".into(),
        ])
        .expect("real args");
        assert!(!real.demo);
        assert_eq!(real.wait_pid, Some(4242));
        assert_eq!(real.from_version, "0.6.4");
        assert_eq!(real.to_version, "0.6.5");
        assert_eq!(real.ready_file, Some(PathBuf::from("/tmp/ready.flag")));

        assert!(parse_updater_args(&["--apply-update".into()]).is_none());
        assert!(parse_updater_args(&["--vault".into(), "/tmp".into()]).is_none());
    }

    #[test]
    fn parse_updated_from_extracts_version() {
        assert_eq!(
            parse_updated_from(&["--updated-from".into(), "0.6.4".into()]),
            Some("0.6.4".into())
        );
        assert_eq!(parse_updated_from(&["--updated-from".into()]), None);
        assert_eq!(parse_updated_from(&["--vault".into(), "x".into()]), None);
    }

    #[test]
    fn copy_dir_recursive_with_progress_copies_nested_files_and_reports_monotonic_progress() {
        let base = std::env::temp_dir().join(format!("jiyue-copy-test-{}", std::process::id()));
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(src.join("nested")).expect("mkdir");
        std::fs::write(src.join("a.txt"), "alpha").expect("write a");
        std::fs::write(src.join("nested").join("b.txt"), "beta").expect("write b");

        let mut events = Vec::new();
        let copied = copy_dir_recursive_with_progress(&src, &dst, |d, t| events.push((d, t)))
            .expect("copy dir");
        assert_eq!(copied, 2);
        assert_eq!(events, vec![(1, 2), (2, 2)]);
        assert_eq!(std::fs::read_to_string(dst.join("a.txt")).unwrap(), "alpha");
        assert_eq!(
            std::fs::read_to_string(dst.join("nested").join("b.txt")).unwrap(),
            "beta"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_self_update_target_prefers_appimage_env() {
        let fallback = PathBuf::from("/tmp/.mount_abc/usr/bin/jiyue");
        assert_eq!(
            resolve_self_update_target(
                fallback.clone(),
                Some(OsString::from("/opt/Jiyue.AppImage"))
            ),
            PathBuf::from("/opt/Jiyue.AppImage")
        );
        assert_eq!(
            resolve_self_update_target(fallback.clone(), Some(OsString::new())),
            fallback
        );
        assert_eq!(resolve_self_update_target(fallback.clone(), None), fallback);
    }

    #[test]
    fn extract_zip_with_progress_extracts_nested_and_reports_progress() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("jiyue-zip-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("mkdir");
        let zip_path = base.join("pkg.zip");
        let out_dir = base.join("out");

        {
            let file = std::fs::File::create(&zip_path).expect("create zip");
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("a.txt", opts).expect("entry a");
            zw.write_all(b"alpha").expect("write a");
            zw.start_file("sub/b.txt", opts).expect("entry b");
            zw.write_all(b"beta").expect("write b");
            zw.finish().expect("finish zip");
        }

        let mut events = Vec::new();
        let count = extract_zip_with_progress(&zip_path, &out_dir, |d, t| events.push((d, t)))
            .expect("extract");
        assert_eq!(count, 2);
        assert_eq!(events, vec![(1, 2), (2, 2)]);
        assert_eq!(
            std::fs::read_to_string(out_dir.join("a.txt")).unwrap(),
            "alpha"
        );
        assert_eq!(
            std::fs::read_to_string(out_dir.join("sub").join("b.txt")).unwrap(),
            "beta"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn copy_dir_recursive_with_progress_rolls_back_on_midway_failure() {
        let base = std::env::temp_dir().join(format!("jiyue-rollback-test-{}", std::process::id()));
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&src).expect("mkdir src");
        std::fs::create_dir_all(dst.join("b.txt")).expect("mkdir blocking dir");
        std::fs::write(src.join("a.txt"), "new-a").expect("write new a");
        std::fs::write(src.join("b.txt"), "new-b").expect("write new b");
        std::fs::write(dst.join("a.txt"), "old-a").expect("write old a");

        let mut rolled_back = false;
        let res = copy_dir_with_rollback_and_progress(&src, &dst, |_, _| {}, || rolled_back = true);
        assert!(res.is_err(), "copying over a directory must fail");
        assert!(rolled_back, "rollback callback must fire");
        assert_eq!(std::fs::read_to_string(dst.join("a.txt")).unwrap(), "old-a");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cleanup_updater_artifacts_removes_stale_files() {
        let dir = std::env::temp_dir().join(format!("jiyue-cleanup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let helper = updater_helper_path_in(&dir);
        let flag = dir.join("updater-ready-999.flag");
        let pkg = dir.join("Jiyue-0.6.4-x64.msi");
        let part = dir.join("Jiyue-0.6.5-x64.msi.part");
        let keep = dir.join("update.log");
        std::fs::write(&helper, "bin").expect("write helper");
        std::fs::write(&flag, "ok").expect("write flag");
        std::fs::write(&pkg, "msi").expect("write msi");
        std::fs::write(&part, "part").expect("write part");
        std::fs::write(&keep, "log").expect("write log");

        // Fresh packages remain when remove_installers = false.
        cleanup_updater_artifacts_in(&dir, false, Duration::from_secs(3600));
        assert!(!helper.exists());
        assert!(!flag.exists());
        assert!(pkg.exists());
        assert!(part.exists());
        assert!(keep.exists());

        // Post-upgrade cleanup removes installer caches while preserving update.log.
        cleanup_updater_artifacts_in(&dir, true, Duration::from_secs(3600));
        assert!(!pkg.exists());
        assert!(!part.exists());
        assert!(keep.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flatpak_detection_checks_non_empty_id() {
        use std::ffi::OsStr;
        assert!(!is_flatpak_env(None));
        assert!(!is_flatpak_env(Some(OsStr::new(""))));
        assert!(is_flatpak_env(Some(OsStr::new(
            "io.github.limitcool.jiyue"
        ))));
        #[cfg(feature = "no-self-update")]
        assert!(is_update_disabled());
    }
}
