use crate::core::is_safe_relative_path;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/dimenshade-official/envori/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/dimenshade-official/envori/releases/latest";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";

const MAX_API_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHECKSUMS_BYTES: u64 = 256 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatePackageKind {
    WindowsPortableZip,
    MacOsAppBundleZip,
    LinuxTarGz,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub tag_name: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub checksums_url: String,
    pub html_url: String,
    pub package_kind: UpdatePackageKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate { current_version: String },
    UpdateAvailable(UpdateInfo),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateApplyOutcome {
    RelaunchReady { executable: PathBuf },
    DeferredHelperSpawned,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Returns `(asset_filename, kind)` matching the current OS and CPU architecture.
pub fn current_platform_asset() -> Result<(&'static str, UpdatePackageKind), String> {
    if cfg!(target_os = "windows") {
        Ok((
            "Envori-windows-x86_64-portable.zip",
            UpdatePackageKind::WindowsPortableZip,
        ))
    } else if cfg!(target_os = "macos") {
        Ok((
            "Envori-macos-universal.zip",
            UpdatePackageKind::MacOsAppBundleZip,
        ))
    } else if cfg!(all(unix, not(target_os = "macos"))) {
        if std::env::consts::ARCH != "x86_64" {
            return Err(format!(
                "Prebuilt Linux updates target x86_64 (current arch: {}).",
                std::env::consts::ARCH
            ));
        }
        Ok(("Envori-linux-x86_64.tar.gz", UpdatePackageKind::LinuxTarGz))
    } else {
        Err("In-app updates are not supported on this platform.".to_string())
    }
}

/// Normalizes a version/tag string by trimming whitespace and a leading `'v'`/`'V'`.
pub fn normalize_version(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

/// Parses `MAJOR.MINOR.PATCH[-PRERELEASE]` into `(major, minor, patch, is_prerelease)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let cleaned = normalize_version(raw);
    if cleaned.is_empty() {
        return None;
    }
    let (core, is_pre) = match cleaned.split_once('-') {
        Some((left, _)) => (left, true),
        None => match cleaned.split_once('+') {
            Some((left, _)) => (left, false),
            None => (cleaned, false),
        },
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, is_pre))
}

/// Returns `true` strictly when `candidate` represents a newer version than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let Some((cmaj, cmin, cpat, cpre)) = parse_semver(current) else {
        return false;
    };
    let Some((nmaj, nmin, npat, npre)) = parse_semver(candidate) else {
        return false;
    };
    match (nmaj, nmin, npat).cmp(&(cmaj, cmin, cpat)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => cpre && !npre,
    }
}

fn is_allowed_download_url(url: &str, allow_loopback_http: bool) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    if allow_loopback_http
        && (url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"))
    {
        return true;
    }
    false
}

/// Parses `SHA256SUMS.txt` formatted lines (`<hex>  <filename>`) into `{ filename -> lowercase_hex }`.
pub fn parse_sha256_sums(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut split = trimmed.splitn(2, char::is_whitespace);
        let Some(hash) = split.next() else { continue };
        let Some(rest) = split.next() else { continue };
        let hex_lower = hash.trim().to_ascii_lowercase();
        if hex_lower.len() != 64 || !hex_lower.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let fname = rest
            .trim()
            .trim_start_matches('*')
            .trim_start_matches("./")
            .replace('\\', "/");
        let base = fname.rsplit('/').next().unwrap_or(&fname).to_string();
        if !base.is_empty() {
            map.insert(base, hex_lower);
        }
    }
    map
}

pub fn sha256_hex_reader<R: Read>(mut reader: R) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(hex_encode(&digest))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("Failed to read update file: {}", e))?;
    let actual =
        sha256_hex_reader(file).map_err(|e| format!("Failed to hash update archive: {}", e))?;
    if actual != expected_hex.trim().to_ascii_lowercase() {
        return Err(format!(
            "SHA-256 verification failed (expected {}, got {}).",
            expected_hex, actual
        ));
    }
    Ok(())
}

fn build_http_agent(timeout_secs: u64) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .user_agent(format!("Envori/{}", current_app_version()))
        .build();
    config.into()
}

pub fn check_latest_release() -> Result<UpdateCheckOutcome, String> {
    check_latest_release_from(GITHUB_LATEST_RELEASE_API, current_app_version())
}

pub fn check_latest_release_from(
    api_url: &str,
    current_version: &str,
) -> Result<UpdateCheckOutcome, String> {
    let allow_http = is_allowed_download_url(api_url, true) && !api_url.starts_with("https://");
    if !is_allowed_download_url(api_url, allow_http) {
        return Err("Refusing insecure non-HTTPS update endpoint.".to_string());
    }

    let (asset_name, package_kind) = current_platform_asset()?;
    let agent = build_http_agent(15);
    let mut resp = agent
        .get(api_url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Update check request failed: {}", e))?;

    let release: GitHubRelease = resp
        .body_mut()
        .with_config()
        .limit(MAX_API_JSON_BYTES)
        .read_json()
        .map_err(|e| format!("Failed to parse release metadata: {}", e))?;

    if release.draft || release.prerelease {
        return Ok(UpdateCheckOutcome::UpToDate {
            current_version: current_version.to_string(),
        });
    }

    let latest_version = normalize_version(&release.tag_name).to_string();
    if !is_newer_version(current_version, &latest_version) {
        return Ok(UpdateCheckOutcome::UpToDate {
            current_version: current_version.to_string(),
        });
    }

    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| {
            format!(
                "Release v{} does not include package {}.",
                latest_version, asset_name
            )
        })?;

    let checksums = release
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_ASSET_NAME)
        .ok_or_else(|| {
            format!(
                "Release v{} is missing {} verification manifest.",
                latest_version, CHECKSUMS_ASSET_NAME
            )
        })?;

    if !is_allowed_download_url(&asset.browser_download_url, allow_http)
        || !is_allowed_download_url(&checksums.browser_download_url, allow_http)
    {
        return Err("Refusing non-HTTPS release asset download URL.".to_string());
    }

    let html_url = if release.html_url.is_empty() {
        RELEASES_PAGE_URL.to_string()
    } else {
        release.html_url
    };

    Ok(UpdateCheckOutcome::UpdateAvailable(UpdateInfo {
        current_version: current_version.to_string(),
        latest_version,
        tag_name: release.tag_name,
        asset_name: asset.name.clone(),
        asset_url: asset.browser_download_url.clone(),
        asset_size: asset.size,
        checksums_url: checksums.browser_download_url.clone(),
        html_url,
        package_kind,
    }))
}

fn unique_stage_dir(parent: &Path) -> Result<PathBuf, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stage = parent.join(format!(
        ".envori-update-stage-{}-{}",
        std::process::id(),
        ts
    ));
    fs::create_dir_all(&stage).map_err(|e| format!("Failed to create staging dir: {}", e))?;
    Ok(stage)
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".envori-write-test-{}", std::process::id()));
    match File::create(&probe) {
        Ok(f) => {
            drop(f);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Removes leftover `.old`, `.new`, and staging folders left by an earlier in-place update.
pub fn cleanup_stale_update_artifacts() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else { return };
    cleanup_dir_artifacts(dir);
    if cfg!(target_os = "macos") {
        if let Some(app_parent) =
            detect_macos_app_bundle(&exe).and_then(|b| b.parent().map(Path::to_path_buf))
        {
            cleanup_dir_artifacts(&app_parent);
        }
    }
}

fn cleanup_dir_artifacts(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name.starts_with("envori.exe.old")
            || name.starts_with("envori.old")
            || name.starts_with("envori.exe.new")
            || name.starts_with("envori.new")
            || name.starts_with(".envori-update-stage-")
            || name.starts_with(".envori-write-test-")
        {
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
        } else if name.starts_with("Envori.app.old-") && path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn download_verified_archive<F>(
    info: &UpdateInfo,
    stage_dir: &Path,
    allow_loopback_http: bool,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u64, u64),
{
    if !is_allowed_download_url(&info.checksums_url, allow_loopback_http)
        || !is_allowed_download_url(&info.asset_url, allow_loopback_http)
    {
        return Err("Refusing insecure update URL.".to_string());
    }

    let meta_agent = build_http_agent(20);
    let checksums_txt = meta_agent
        .get(&info.checksums_url)
        .call()
        .map_err(|e| format!("Failed to fetch SHA256SUMS.txt: {}", e))?
        .body_mut()
        .with_config()
        .limit(MAX_CHECKSUMS_BYTES)
        .read_to_string()
        .map_err(|e| format!("Failed to read SHA256SUMS.txt: {}", e))?;

    let sums = parse_sha256_sums(&checksums_txt);
    let expected_hash = sums.get(&info.asset_name).ok_or_else(|| {
        format!(
            "{} does not list checksum for {}.",
            CHECKSUMS_ASSET_NAME, info.asset_name
        )
    })?;

    let dl_agent = build_http_agent(180);
    let mut resp = dl_agent
        .get(&info.asset_url)
        .call()
        .map_err(|e| format!("Failed to download {}: {}", info.asset_name, e))?;

    let content_len = resp.body().content_length().unwrap_or(info.asset_size);

    let archive_path = stage_dir.join(&info.asset_name);
    let mut out_file =
        File::create(&archive_path).map_err(|e| format!("Failed to create temp archive: {}", e))?;

    let mut reader = resp
        .body_mut()
        .with_config()
        .limit(MAX_ARCHIVE_BYTES)
        .reader();
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download interrupted: {}", e))?;
        if n == 0 {
            break;
        }
        out_file
            .write_all(&buf[..n])
            .map_err(|e| format!("Failed to write update file: {}", e))?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        on_progress(downloaded, content_len);
    }
    out_file
        .flush()
        .map_err(|e| format!("Failed to flush downloaded update: {}", e))?;
    drop(out_file);

    let actual_hex = hex_encode(&hasher.finalize());
    if actual_hex != *expected_hash {
        let _ = fs::remove_file(&archive_path);
        return Err(format!(
            "Integrity check failed for {} (expected {}, got {}).",
            info.asset_name, expected_hash, actual_hex
        ));
    }

    Ok(archive_path)
}

pub fn download_and_apply_update<F>(
    info: &UpdateInfo,
    on_progress: F,
) -> Result<UpdateApplyOutcome, String>
where
    F: FnMut(u64, u64),
{
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve current executable path: {}", e))?;
    download_and_apply_update_to_target(info, &current_exe, false, on_progress)
}

pub fn download_and_apply_update_to_target<F>(
    info: &UpdateInfo,
    target_exe: &Path,
    allow_loopback_http: bool,
    on_progress: F,
) -> Result<UpdateApplyOutcome, String>
where
    F: FnMut(u64, u64),
{
    let exe_dir = target_exe
        .parent()
        .ok_or_else(|| "Target executable has no parent directory.".to_string())?;

    let stage_parent = if is_dir_writable(exe_dir) {
        exe_dir.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    let stage_dir = unique_stage_dir(&stage_parent)?;

    let res = (|| {
        let archive_path =
            download_verified_archive(info, &stage_dir, allow_loopback_http, on_progress)?;
        match info.package_kind {
            UpdatePackageKind::WindowsPortableZip => {
                apply_windows_zip_update(&archive_path, target_exe, &stage_dir)
            }
            UpdatePackageKind::MacOsAppBundleZip => {
                apply_macos_zip_update(&archive_path, target_exe, &stage_dir)
            }
            UpdatePackageKind::LinuxTarGz => {
                apply_linux_tar_update(&archive_path, target_exe, &stage_dir)
            }
        }
    })();

    if !matches!(res, Ok(UpdateApplyOutcome::DeferredHelperSpawned)) {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    res
}

fn extract_zip_binary(
    archive_path: &Path,
    target_filename: &str,
    dest_file: &Path,
) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("Failed to open update zip: {}", e))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid update zip archive: {}", e))?;

    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {}", e))?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let matches_name = rel
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(target_filename));
        if matches_name {
            let mut out = File::create(dest_file)
                .map_err(|e| format!("Failed to create extracted executable: {}", e))?;
            io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to extract executable: {}", e))?;
            out.flush()
                .map_err(|e| format!("Failed to flush extracted executable: {}", e))?;
            return Ok(());
        }
    }

    Err(format!(
        "Updated binary '{}' was not found inside archive.",
        target_filename
    ))
}

fn apply_windows_zip_update(
    archive_path: &Path,
    target_exe: &Path,
    stage_dir: &Path,
) -> Result<UpdateApplyOutcome, String> {
    let exe_dir = target_exe
        .parent()
        .ok_or_else(|| "Missing executable directory.".to_string())?;
    let staged_bin = stage_dir.join("envori.exe");
    extract_zip_binary(archive_path, "envori.exe", &staged_bin)?;

    if !is_dir_writable(exe_dir) {
        return Err(format!(
            "Install folder {} requires administrator permission to update. Install user-scoped or update manually.",
            exe_dir.display()
        ));
    }

    let same_dir_new = exe_dir.join(format!("envori.exe.new.{}", std::process::id()));
    fs::rename(&staged_bin, &same_dir_new)
        .or_else(|_| fs::copy(&staged_bin, &same_dir_new).map(|_| ()))
        .map_err(|e| format!("Failed to prepare replacement binary: {}", e))?;

    if target_exe.exists() {
        let backup_exe = exe_dir.join(format!("envori.exe.old.{}", std::process::id()));
        if fs::rename(target_exe, &backup_exe).is_ok() {
            if let Err(err) = fs::rename(&same_dir_new, target_exe) {
                let _ = fs::rename(&backup_exe, target_exe);
                return Err(format!(
                    "Failed to move updated executable into place: {}",
                    err
                ));
            }
            return Ok(UpdateApplyOutcome::RelaunchReady {
                executable: target_exe.to_path_buf(),
            });
        }

        // Fallback if current executable rename is temporarily blocked by Windows/AV handle
        #[cfg(target_os = "windows")]
        {
            spawn_windows_post_exit_swap(&same_dir_new, target_exe)?;
            return Ok(UpdateApplyOutcome::DeferredHelperSpawned);
        }
        #[cfg(not(target_os = "windows"))]
        {
            return Err("Could not rename active target executable.".to_string());
        }
    }

    fs::rename(&same_dir_new, target_exe)
        .map_err(|e| format!("Failed to place updated executable: {}", e))?;
    Ok(UpdateApplyOutcome::RelaunchReady {
        executable: target_exe.to_path_buf(),
    })
}

#[cfg(target_os = "windows")]
fn spawn_windows_post_exit_swap(new_exe: &Path, target_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    let new_ps = new_exe.to_string_lossy().replace('\'', "''");
    let target_ps = target_exe.to_string_lossy().replace('\'', "''");
    let pid = std::process::id();
    let script = format!(
        "$p = Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
         if ($p) {{ $p.WaitForExit(15000) | Out-Null }}; \
         Start-Sleep -Milliseconds 250; \
         for ($i=0; $i -lt 20; $i++) {{ \
           try {{ Move-Item -LiteralPath '{new_ps}' -Destination '{target_ps}' -Force; break }} \
           catch {{ Start-Sleep -Milliseconds 300 }} \
         }}; \
         if (Test-Path -LiteralPath '{target_ps}') {{ Start-Process -FilePath '{target_ps}' }}"
    );
    let encoded = crate::platform::encode_utf16le_base64(&script);
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-EncodedCommand",
            &encoded,
        ])
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("Failed to spawn post-exit updater: {}", e))?;
    Ok(())
}

fn detect_macos_app_bundle(exe_path: &Path) -> Option<PathBuf> {
    let macos_dir = exe_path.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let app_bundle = contents_dir.parent()?;
    if app_bundle
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    {
        return Some(app_bundle.to_path_buf());
    }
    None
}

fn apply_macos_zip_update(
    archive_path: &Path,
    target_exe: &Path,
    stage_dir: &Path,
) -> Result<UpdateApplyOutcome, String> {
    let extract_root = stage_dir.join("extracted");
    fs::create_dir_all(&extract_root)
        .map_err(|e| format!("Failed to create macOS staging folder: {}", e))?;

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("ditto")
            .args([
                "-xk",
                &archive_path.to_string_lossy(),
                &extract_root.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Failed to run ditto extractor: {}", e))?;
        if !status.success() {
            return Err("ditto failed while extracting macOS update.".to_string());
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let staged_bin = extract_root.join("envori");
        extract_zip_binary(archive_path, "envori", &staged_bin)?;
    }

    if let Some(app_bundle) = detect_macos_app_bundle(target_exe) {
        let new_bundle = extract_root.join("Envori.app");
        if !new_bundle.is_dir() {
            return Err("Updated Envori.app bundle not found in archive.".to_string());
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("xattr")
                .args(["-cr", &new_bundle.to_string_lossy()])
                .status();
        }
        let Some(bundle_parent) = app_bundle.parent() else {
            return Err("Invalid macOS .app bundle parent.".to_string());
        };
        if !is_dir_writable(bundle_parent) {
            return Err(format!(
                "Cannot write to {}. Move Envori.app to a user-writable folder or install manually.",
                bundle_parent.display()
            ));
        }
        let backup_bundle = bundle_parent.join(format!("Envori.app.old-{}", std::process::id()));
        if app_bundle.exists() {
            fs::rename(&app_bundle, &backup_bundle)
                .map_err(|e| format!("Failed to stage existing Envori.app: {}", e))?;
        }
        if let Err(err) = fs::rename(&new_bundle, &app_bundle) {
            if backup_bundle.exists() {
                let _ = fs::rename(&backup_bundle, &app_bundle);
            }
            return Err(format!("Failed to install updated Envori.app: {}", err));
        }
        let _ = fs::remove_dir_all(&backup_bundle);
        return Ok(UpdateApplyOutcome::RelaunchReady {
            executable: app_bundle,
        });
    }

    // Standalone Unix executable outside .app bundle
    let extracted_bin = if extract_root
        .join("Envori.app/Contents/MacOS/envori")
        .is_file()
    {
        extract_root.join("Envori.app/Contents/MacOS/envori")
    } else {
        extract_root.join("envori")
    };
    if !extracted_bin.is_file() {
        return Err("Updated macOS binary missing from archive.".to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&extracted_bin, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to set executable permissions: {}", e))?;
    }
    let exe_dir = target_exe
        .parent()
        .ok_or_else(|| "Missing target directory.".to_string())?;
    let staged_sibling = exe_dir.join(format!("envori.new.{}", std::process::id()));
    fs::rename(&extracted_bin, &staged_sibling)
        .or_else(|_| fs::copy(&extracted_bin, &staged_sibling).map(|_| ()))
        .map_err(|e| format!("Failed to stage binary: {}", e))?;
    fs::rename(&staged_sibling, target_exe)
        .map_err(|e| format!("Failed to swap updated binary: {}", e))?;
    Ok(UpdateApplyOutcome::RelaunchReady {
        executable: target_exe.to_path_buf(),
    })
}

fn apply_linux_tar_update(
    archive_path: &Path,
    target_exe: &Path,
    stage_dir: &Path,
) -> Result<UpdateApplyOutcome, String> {
    let gz_file = File::open(archive_path)
        .map_err(|e| format!("Failed to open Linux update archive: {}", e))?;
    let decoder = flate2::read::GzDecoder::new(gz_file);
    let mut archive = tar::Archive::new(decoder);

    let staged_bin = stage_dir.join("envori");
    let mut found = false;

    for entry_res in archive
        .entries()
        .map_err(|e| format!("Failed to inspect Linux tar archive: {}", e))?
    {
        let mut entry =
            entry_res.map_err(|e| format!("Corrupt entry in Linux tar archive: {}", e))?;
        let path = entry
            .path()
            .map_err(|e| format!("Invalid path in Linux tar archive: {}", e))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let rel_str = path.to_string_lossy();
        let is_envori_bin = is_safe_relative_path(&rel_str)
            && path.file_name().and_then(|n| n.to_str()) == Some("envori");
        if is_envori_bin {
            let mut out = File::create(&staged_bin)
                .map_err(|e| format!("Failed to create extracted binary: {}", e))?;
            io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to extract binary: {}", e))?;
            out.flush()
                .map_err(|e| format!("Failed to flush binary: {}", e))?;
            found = true;
            break;
        }
    }

    if !found {
        return Err("Updated 'envori' binary was not found in .tar.gz archive.".to_string());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&staged_bin, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to chmod updated binary: {}", e))?;
    }

    let exe_dir = target_exe
        .parent()
        .ok_or_else(|| "Target executable has no parent directory.".to_string())?;

    if is_dir_writable(exe_dir) {
        let same_dir_new = exe_dir.join(format!("envori.new.{}", std::process::id()));
        fs::rename(&staged_bin, &same_dir_new)
            .or_else(|_| fs::copy(&staged_bin, &same_dir_new).map(|_| ()))
            .map_err(|e| format!("Failed to stage Linux binary: {}", e))?;
        fs::rename(&same_dir_new, target_exe)
            .map_err(|e| format!("Failed to replace running executable: {}", e))?;
        return Ok(UpdateApplyOutcome::RelaunchReady {
            executable: target_exe.to_path_buf(),
        });
    }

    // Root-owned install (e.g. .deb /usr/bin/envori): use native PolicyKit pkexec
    let status = Command::new("pkexec")
        .args([
            "install",
            "-m",
            "0755",
            &staged_bin.to_string_lossy(),
            &target_exe.to_string_lossy(),
        ])
        .status()
        .map_err(|e| {
            format!(
                "Permission denied writing {} (pkexec unavailable: {})",
                exe_dir.display(),
                e
            )
        })?;
    if !status.success() {
        return Err(format!(
            "Administrator authorization required to update {}.",
            target_exe.display()
        ));
    }
    Ok(UpdateApplyOutcome::RelaunchReady {
        executable: target_exe.to_path_buf(),
    })
}

pub fn relaunch_and_exit(target: &Path) -> Result<(), String> {
    if cfg!(target_os = "macos")
        && target
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
    {
        Command::new("open")
            .args(["-n", &target.to_string_lossy()])
            .spawn()
            .map_err(|e| format!("Failed to reopen Envori.app: {}", e))?;
    } else {
        Command::new(target)
            .spawn()
            .map_err(|e| format!("Failed to launch updated Envori: {}", e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "envori_upd_test_{}_{}_{}",
            name,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn test_semver_comparison_and_normalization() {
        assert!(!is_newer_version("1.1.0", "v1.0.0"));
        assert!(!is_newer_version("1.1.0", "1.1.0"));
        assert!(is_newer_version("1.1.0", "v1.1.1"));
        assert!(is_newer_version("1.1.0", "1.2.0"));
        assert!(is_newer_version("1.9.9", "2.0.0"));
        assert!(is_newer_version("1.1.0-rc1", "1.1.0"));
        assert!(!is_newer_version("1.1.0", "1.1.0-rc2"));
        assert!(!is_newer_version("invalid", "1.2.0"));
    }

    #[test]
    fn test_parse_sha256_sums_and_verification() {
        let sample = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  Envori-windows-x86_64-portable.zip
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *./dist/Envori-macos-universal.zip
# comment line
badhash not_hex.zip
";
        let map = parse_sha256_sums(sample);
        assert_eq!(
            map.get("Envori-windows-x86_64-portable.zip")
                .map(String::as_str),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            map.get("Envori-macos-universal.zip").map(String::as_str),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert!(!map.contains_key("not_hex.zip"));

        let tmp = temp_dir("sha");
        let empty_file = tmp.join("empty.bin");
        fs::write(&empty_file, b"").unwrap();
        verify_file_sha256(
            &empty_file,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        )
        .unwrap();
        assert!(verify_file_sha256(
            &empty_file,
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        )
        .is_err());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_detect_macos_app_bundle_helper() {
        let app_exe = Path::new("/Applications/Envori.app/Contents/MacOS/envori");
        assert_eq!(
            detect_macos_app_bundle(app_exe),
            Some(PathBuf::from("/Applications/Envori.app"))
        );
        assert_eq!(
            detect_macos_app_bundle(Path::new("/usr/local/bin/envori")),
            None
        );
    }

    fn build_mock_platform_archive(asset_name: &str, payload: &[u8]) -> Vec<u8> {
        if asset_name.ends_with(".zip") {
            let mut cursor = io::Cursor::new(Vec::new());
            {
                let mut writer = zip::ZipWriter::new(&mut cursor);
                let opts = zip::write::SimpleFileOptions::default();
                let entry_name = if asset_name.contains("windows") {
                    "envori.exe"
                } else {
                    "Envori.app/Contents/MacOS/envori"
                };
                writer.start_file(entry_name, opts).unwrap();
                writer.write_all(payload).unwrap();
                writer.finish().unwrap();
            }
            cursor.into_inner()
        } else {
            let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            let mut tar_builder = tar::Builder::new(enc);
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, "envori", payload)
                .unwrap();
            let enc = tar_builder.into_inner().unwrap();
            enc.finish().unwrap()
        }
    }

    #[test]
    fn test_end_to_end_local_http_check_verify_and_replace() {
        let (asset_name, _) = current_platform_asset().unwrap();
        let new_payload = b"ENVORI_MOCK_BINARY_V1_2_0";
        let archive_bytes = build_mock_platform_archive(asset_name, new_payload);
        let digest = sha256_hex_reader(io::Cursor::new(&archive_bytes)).unwrap();
        let sums_body = format!("{}  {}\n", digest, asset_name);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{}", port);

        let json_body = format!(
            r#"{{
                "tag_name": "v1.2.0",
                "html_url": "https://github.com/dimenshade-official/envori/releases/tag/v1.2.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                    {{
                        "name": "{asset}",
                        "browser_download_url": "{base}/download/{asset}",
                        "size": {size}
                    }},
                    {{
                        "name": "SHA256SUMS.txt",
                        "browser_download_url": "{base}/download/SHA256SUMS.txt",
                        "size": {sums_len}
                    }}
                ]
            }}"#,
            asset = asset_name,
            base = base_url,
            size = archive_bytes.len(),
            sums_len = sums_body.len()
        );

        // Serve 3 requests: /latest JSON, SHA256SUMS.txt, archive download
        let handle = thread::spawn(move || {
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req_buf = [0u8; 4096];
                let n = stream.read(&mut req_buf).unwrap();
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let (status, ctype, body): (&str, &str, Vec<u8>) = if first_line.contains("/latest")
                {
                    ("200 OK", "application/json", json_body.as_bytes().to_vec())
                } else if first_line.contains("SHA256SUMS.txt") {
                    ("200 OK", "text/plain", sums_body.as_bytes().to_vec())
                } else {
                    ("200 OK", "application/octet-stream", archive_bytes.clone())
                };
                let head = format!(
                    "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    status,
                    ctype,
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
                stream.flush().unwrap();
            }
        });

        let api_url = format!("{}/latest", base_url);
        let outcome = check_latest_release_from(&api_url, "1.1.0").unwrap();
        let info = match outcome {
            UpdateCheckOutcome::UpdateAvailable(info) => info,
            other => panic!("Expected UpdateAvailable, got {:?}", other),
        };
        assert_eq!(info.latest_version, "1.2.0");

        let target_root = temp_dir("apply");
        let exe_filename = if cfg!(target_os = "windows") {
            "envori.exe"
        } else {
            "envori"
        };
        let target_exe = target_root.join(exe_filename);
        fs::write(&target_exe, b"OLD_BINARY_V1_1_0").unwrap();

        let mut progress_calls = 0usize;
        let apply_res =
            download_and_apply_update_to_target(&info, &target_exe, true, |dl, _tot| {
                if dl > 0 {
                    progress_calls += 1;
                }
            })
            .unwrap();
        assert!(progress_calls >= 1);
        assert!(matches!(
            apply_res,
            UpdateApplyOutcome::RelaunchReady { .. }
        ));
        assert_eq!(fs::read(&target_exe).unwrap(), new_payload);

        // Cleanup removes leftover .old backup files created by Windows atomic swap
        cleanup_dir_artifacts(&target_root);
        let _ = fs::remove_dir_all(&target_root);
        handle.join().unwrap();
    }
}
