//! Self-updating module for Jiyue (霁月).
//!
//! Provides clean, lightweight auto-update checks via GitHub Releases API, asset matching
//! for the current operating system and architecture, stream downloading with progress reports,
//! SHA-256 verification against `SHA256SUMS`, and silent in-place installation on Windows.

use std::path::{Path, PathBuf};
#[cfg(not(feature = "no-self-update"))]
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

/// Downloads the installer described by `info` into `cache_dir`, streaming progress via callback.
#[cfg(not(feature = "no-self-update"))]
pub fn download_installer<F>(info: &UpdateInfo, progress: F) -> Result<PathBuf, String>
where
    F: Fn(f32, u64, u64),
{
    let cache_dir = update_cache_dir();
    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("创建更新目录失败: {e}"))?;

    let final_path = cache_dir.join(&info.file_name);
    let part_path = cache_dir.join(format!("{}.part", info.file_name));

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

    // If file already exists and passes checksum, reuse it directly!
    if final_path.exists()
        && let Some(ref hash) = expected_hash
        && let Ok(true) = verify_file_sha256(&final_path, hash)
    {
        progress(1.0, info.file_size, info.file_size);
        return Ok(final_path);
    }

    let mut resp = client
        .get(&info.download_url)
        .send()
        .map_err(|e| format!("下载安装包失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("下载请求失败 (HTTP {})", resp.status()));
    }

    let total_size = resp.content_length().unwrap_or(info.file_size);
    let mut file =
        std::fs::File::create(&part_path).map_err(|e| format!("创建临时文件失败: {e}"))?;

    use std::io::Read;
    let mut buffer = [0u8; 16384]; // 16KB buffer
    let mut downloaded: u64 = 0;

    loop {
        let n = resp
            .read(&mut buffer)
            .map_err(|e| format!("读取下载数据失败: {e}"))?;
        if n == 0 {
            break;
        }
        use std::io::Write;
        file.write_all(&buffer[..n])
            .map_err(|e| format!("写入文件失败: {e}"))?;
        downloaded += n as u64;
        let p = if total_size > 0 {
            (downloaded as f32 / total_size as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        progress(p, downloaded, total_size);
    }

    file.sync_all().map_err(|e| format!("同步文件失败: {e}"))?;
    drop(file);

    // Verify hash if available
    if let Some(ref hash) = expected_hash {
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

    Ok(final_path)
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

#[cfg(any(windows, test))]
fn windows_zip_update_script() -> &'static str {
    concat!(
        "Start-Sleep -Milliseconds 600; ",
        "Wait-Process -Id ([int]$env:JIYUE_PID) -Timeout 15 -ErrorAction SilentlyContinue; ",
        "$tmpDir = Join-Path $env:TEMP ('jiyue-update-' + $PID); ",
        "try { ",
        "if (Test-Path -LiteralPath $tmpDir) { Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue }; ",
        "Expand-Archive -LiteralPath $env:JIYUE_ZIP -DestinationPath $tmpDir -Force -ErrorAction Stop; ",
        "$copied = $false; ",
        "$lastErr = ''; ",
        "for ($i = 0; $i -lt 20; $i++) { ",
        "try { ",
        "Copy-Item -Path (Join-Path $tmpDir '*') -Destination $env:JIYUE_DIR -Recurse -Force -ErrorAction Stop; ",
        "$copied = $true; break ",
        "} catch { ",
        "$lastErr = $_.Exception.Message; ",
        "Start-Sleep -Milliseconds 500 ",
        "} ",
        "}; ",
        "if (-not $copied -and $env:JIYUE_LOG) { ",
        "('zip update copy failed: ' + $lastErr) | Out-File -LiteralPath $env:JIYUE_LOG -Encoding utf8 -Append ",
        "} ",
        "} catch { ",
        "if ($env:JIYUE_LOG) { ",
        "('zip update failed: ' + $_.Exception.Message) | Out-File -LiteralPath $env:JIYUE_LOG -Encoding utf8 -Append ",
        "} ",
        "} finally { ",
        "Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue ",
        "}; ",
        "if (Test-Path -LiteralPath $env:JIYUE_EXE) { ",
        "Start-Process -FilePath $env:JIYUE_EXE -WorkingDirectory $env:JIYUE_DIR ",
        "}"
    )
}

#[cfg(any(windows, test))]
fn windows_msi_update_script() -> &'static str {
    concat!(
        "Start-Sleep -Milliseconds 600; ",
        "Wait-Process -Id ([int]$env:JIYUE_PID) -Timeout 15 -ErrorAction SilentlyContinue; ",
        "$msiArgs = @('/i', ('\"' + $env:JIYUE_MSI + '\"'), '/qn', '/norestart'); ",
        "if ($env:JIYUE_LOG) { ",
        "$msiArgs += @('/l*v', ('\"' + $env:JIYUE_LOG + '\"')) ",
        "}; ",
        "$proc = Start-Process -FilePath 'msiexec.exe' -ArgumentList $msiArgs -Wait -PassThru -WindowStyle Hidden; ",
        "if ($proc -and $proc.ExitCode -ne 0 -and $proc.ExitCode -ne 3010 -and $env:JIYUE_LOG) { ",
        "('msiexec exit code: ' + $proc.ExitCode) | Out-File -LiteralPath $env:JIYUE_LOG -Encoding utf8 -Append ",
        "}; ",
        "$targetExe = $env:JIYUE_EXE; ",
        "if (-not (Test-Path -LiteralPath $targetExe)) { ",
        "try { ",
        "$reg = Get-ItemProperty -Path 'HKCU:\\Software\\Jiyue\\Install' -Name 'InstallFolder' -ErrorAction Stop; ",
        "if ($reg.InstallFolder) { ",
        "$candidate = Join-Path $reg.InstallFolder 'jiyue.exe'; ",
        "if (Test-Path -LiteralPath $candidate) { $targetExe = $candidate } ",
        "} ",
        "} catch {} ",
        "}; ",
        "if (Test-Path -LiteralPath $targetExe) { ",
        "Start-Process -FilePath $targetExe -WorkingDirectory (Split-Path -Parent $targetExe) ",
        "}"
    )
}

/// Applies the update and restarts Jiyue.
/// On Windows, triggers silent MSI installation or portable zip in-place extraction and relaunches the app.
#[cfg(not(feature = "no-self-update"))]
pub fn apply_update_and_restart(installer_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let pid = std::process::id();
        let cache_dir = update_cache_dir();
        let _ = std::fs::create_dir_all(&cache_dir);
        let log_path = cache_dir.join("update.log");
        let is_zip = installer_path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));

        let mut cmd = std::process::Command::new("powershell.exe");
        if is_zip {
            let install_dir = current_exe
                .parent()
                .ok_or_else(|| "无法确定当前程序所在目录".to_string())?;
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                windows_zip_update_script(),
            ])
            .env("JIYUE_PID", pid.to_string())
            .env("JIYUE_ZIP", installer_path.as_os_str())
            .env("JIYUE_DIR", install_dir.as_os_str())
            .env("JIYUE_EXE", current_exe.as_os_str())
            .env("JIYUE_LOG", log_path.as_os_str());
        } else {
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                windows_msi_update_script(),
            ])
            .env("JIYUE_PID", pid.to_string())
            .env("JIYUE_MSI", installer_path.as_os_str())
            .env("JIYUE_EXE", current_exe.as_os_str())
            .env("JIYUE_LOG", log_path.as_os_str());
        }

        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("启动静默升级进程失败: {e}"))?;
        crate::single_instance::remove_lock_for_pid(
            &crate::single_instance::default_lock_path(),
            pid,
            None,
        );
        std::process::exit(0);
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(installer_path)
            .spawn()
            .map_err(|e| format!("打开安装镜像失败: {e}"))?;
        crate::single_instance::remove_lock_for_pid(
            &crate::single_instance::default_lock_path(),
            std::process::id(),
            None,
        );
        std::process::exit(0);
    }

    #[cfg(target_os = "linux")]
    {
        // For AppImage or debian packages
        if installer_path.extension().and_then(|s| s.to_str()) == Some("AppImage") {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(installer_path)
                    .map_err(|e| e.to_string())?
                    .permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(installer_path, perms);
            }
            std::process::Command::new(installer_path)
                .spawn()
                .map_err(|e| format!("启动新版本失败: {e}"))?;
            crate::single_instance::remove_lock_for_pid(
                &crate::single_instance::default_lock_path(),
                std::process::id(),
                None,
            );
            std::process::exit(0);
        } else {
            return Err(format!(
                "安装包已下载至 {}，请在终端中使用包管理器安装",
                installer_path.display()
            ));
        }
    }

    #[allow(unreachable_code)]
    Ok(())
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
    fn windows_update_scripts_stage_and_relaunch_safely() {
        let zip_script = windows_zip_update_script();
        assert!(
            zip_script
                .contains("Expand-Archive -LiteralPath $env:JIYUE_ZIP -DestinationPath $tmpDir")
        );
        assert!(
            zip_script
                .contains("Copy-Item -Path (Join-Path $tmpDir '*') -Destination $env:JIYUE_DIR")
        );
        assert!(zip_script.contains("Remove-Item -LiteralPath $tmpDir"));
        assert!(zip_script.contains("-WorkingDirectory $env:JIYUE_DIR"));

        let msi_script = windows_msi_update_script();
        assert!(msi_script.contains("-PassThru"));
        assert!(msi_script.contains("InstallFolder"));
        assert!(msi_script.contains("-WorkingDirectory (Split-Path -Parent $targetExe)"));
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
