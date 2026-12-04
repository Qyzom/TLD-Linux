use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

pub const URL_TLD_PATCHER_ZIP: &str =
    "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/TLDPatcher.zip";
pub const URL_TLD_LOADER_DLL: &str =
    "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/TLDLoader.dll";
pub const URL_HARMONY_DLL: &str =
    "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/0Harmony.dll";
pub const URL_MONO_CECIL_DLL: &str =
    "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/Mono.Cecil.dll";

const EMBED_BOOTSTRAP_DLL: &[u8] = include_bytes!("../../assets/loader/TLDLoaderBootstrap.dll");
const EMBED_DOORSTOP_INI: &[u8] = include_bytes!("../../assets/loader/doorstop_config.ini");
const EMBED_WINHTTP_DLL: &[u8] = include_bytes!("../../assets/loader/winhttp.dll");

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PatcherMeta {
    pub game_version: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderStatus {
    NotInstalled,
    Installed {
        game_version: Option<String>,
    },
    NeedsRepair {
        missing: Vec<String>,
    },
    GameVersionChanged {
        installed_for: String,
        current: String,
    },
}

pub fn detect_game_version(game_path: &Path) -> Option<String> {
    let news = game_path.join("TheLongDrive_Data/news.txt");
    let content = fs::read_to_string(news).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('v') && trimmed.contains(':') {
            return Some(trimmed.replace(':', ""));
        }
    }
    None
}

pub fn required_loader_files(game_path: &Path) -> Vec<(&'static str, PathBuf)> {
    let managed = game_path.join("TheLongDrive_Data/Managed");
    vec![
        ("winhttp.dll", game_path.join("winhttp.dll")),
        ("doorstop_config.ini", game_path.join("doorstop_config.ini")),
        (
            "TLDLoaderBootstrap.dll",
            managed.join("TLDLoaderBootstrap.dll"),
        ),
        ("TLDLoader.dll", managed.join("TLDLoader.dll")),
        ("0Harmony.dll", managed.join("0Harmony.dll")),
        ("Mono.Cecil.dll", managed.join("Mono.Cecil.dll")),
    ]
}

pub fn check_loader_status(game_path: &Path, prefix_user_path: Option<&Path>) -> LoaderStatus {
    let files = required_loader_files(game_path);
    let mut missing = Vec::new();
    let mut present_count = 0usize;

    for (label, path) in &files {
        if path.exists() {
            present_count += 1;
        } else {
            missing.push((*label).to_string());
        }
    }

    if present_count == 0 {
        return LoaderStatus::NotInstalled;
    }

    if !missing.is_empty() {
        return LoaderStatus::NeedsRepair { missing };
    }

    let current_ver = detect_game_version(game_path);
    if let (Some(prefix), Some(cur)) = (prefix_user_path, &current_ver) {
        let meta_path = prefix.join("Mods/patcher.tldlinux.json");
        if let Ok(raw) = fs::read_to_string(&meta_path) {
            if let Ok(meta) = serde_json::from_str::<PatcherMeta>(&raw) {
                let installed = meta.game_version.trim();
                if !installed.is_empty() && installed != cur.trim() {
                    return LoaderStatus::GameVersionChanged {
                        installed_for: meta.game_version,
                        current: cur.clone(),
                    };
                }
            }
        }
    }

    LoaderStatus::Installed {
        game_version: current_ver,
    }
}

const MAX_DOWNLOAD_BYTES: usize = 256 * 1024 * 1024;
const MAX_ZIP_UNCOMPRESSED_BYTES: usize = 512 * 1024 * 1024;

pub fn safe_extract_zip(bytes: &[u8], dest: &Path) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(dest)
        .with_context(|| format!("Failed to create extraction dir {}", dest.display()))?;
    let canon_dest = fs::canonicalize(dest)?;
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).context("Invalid ZIP archive")?;
    let mut extracted = Vec::new();
    let mut total_uncompressed: usize = 0;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let Some(rel_path) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            bail!("Unsafe path in ZIP archive: {}", file.name());
        };
        if rel_path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            bail!("Unsafe path component in ZIP archive: {}", file.name());
        }

        let out_path = canon_dest.join(&rel_path);
        if file.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            let mut chunk = [0u8; 32 * 1024];
            loop {
                let n = file.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                total_uncompressed = total_uncompressed
                    .checked_add(n)
                    .context("ZIP archive exceeds size limit")?;
                if total_uncompressed > MAX_ZIP_UNCOMPRESSED_BYTES {
                    bail!("ZIP archive exceeds maximum uncompressed size limit");
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            fs::write(&out_path, &buf)?;
            extracted.push(out_path);
        }
    }
    Ok(extracted)
}

pub fn install_loader<F>(
    client: &reqwest::blocking::Client,
    game_path: &Path,
    prefix_user_path: &Path,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(&str),
{
    let managed = game_path.join("TheLongDrive_Data/Managed");
    if !managed.exists() {
        if game_path.join("GameAssembly.dll").exists() || game_path.join("GameAssembly.so").exists()
        {
            bail!(
                "This appears to be an IL2CPP build (beta branch). TLDLoader only supports Mono builds."
            );
        }
        bail!(
            "Managed directory not found at {}. Is this a valid The Long Drive folder?",
            managed.display()
        );
    }

    let mods_dir = prefix_user_path.join("Mods");
    let assets_dir = mods_dir.join("Assets");
    let modpacks_dir = prefix_user_path.join("Modpacks");
    fs::create_dir_all(&mods_dir)?;
    fs::create_dir_all(&modpacks_dir)?;

    let stage_dir = mods_dir.join(".tld_stage");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)?;

    let stage_result = (|| -> Result<()> {
        on_progress("Downloading TLDLoader.dll...");
        download_to_file(client, URL_TLD_LOADER_DLL, &stage_dir.join("TLDLoader.dll"))?;

        on_progress("Downloading 0Harmony.dll...");
        download_to_file(client, URL_HARMONY_DLL, &stage_dir.join("0Harmony.dll"))?;

        on_progress("Downloading Mono.Cecil.dll...");
        download_to_file(client, URL_MONO_CECIL_DLL, &stage_dir.join("Mono.Cecil.dll"))?;

        on_progress("Downloading and extracting TLDPatcher.zip...");
        let patcher_bytes = download_bytes(client, URL_TLD_PATCHER_ZIP)?;
        let stage_assets = stage_dir.join("Assets");
        fs::create_dir_all(&stage_assets)?;
        safe_extract_zip(&patcher_bytes, &stage_assets)?;
        Ok(())
    })();

    if let Err(err) = stage_result {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(err);
    }

    for dll in ["TLDLoader.dll", "0Harmony.dll", "Mono.Cecil.dll"] {
        fs::copy(stage_dir.join(dll), managed.join(dll))?;
    }
    if assets_dir.exists() {
        fs::remove_dir_all(&assets_dir)?;
    }
    fs::rename(stage_dir.join("Assets"), &assets_dir)?;
    let _ = fs::remove_dir_all(&stage_dir);

    on_progress("Writing Doorstop bootstrapper files...");
    fs::write(managed.join("TLDLoaderBootstrap.dll"), EMBED_BOOTSTRAP_DLL)?;
    fs::write(game_path.join("doorstop_config.ini"), EMBED_DOORSTOP_INI)?;
    fs::write(game_path.join("winhttp.dll"), EMBED_WINHTTP_DLL)?;

    let meta = PatcherMeta {
        game_version: detect_game_version(game_path).unwrap_or_default(),
        installed_at: chrono::Utc::now().to_rfc3339(),
    };
    let meta_path = mods_dir.join("patcher.tldlinux.json");
    let meta_json = serde_json::to_string_pretty(&meta)?;
    let tmp_path = mods_dir.join("patcher.tldlinux.json.tmp");
    fs::write(&tmp_path, &meta_json)?;
    fs::rename(&tmp_path, &meta_path)?;

    on_progress("TLDLoader installation complete.");
    Ok(())
}

pub fn uninstall_loader(
    game_path: &Path,
    prefix_user_path: Option<&Path>,
    remove_mods: bool,
) -> Result<()> {
    for (_, path) in required_loader_files(game_path) {
        if path.exists() {
            fs::remove_file(&path)
                .with_context(|| format!("Failed to remove {}", path.display()))?;
        }
    }

    if let Some(prefix) = prefix_user_path {
        let mods_dir = prefix.join("Mods");
        let meta = mods_dir.join("patcher.tldlinux.json");
        if meta.exists() {
            let _ = fs::remove_file(meta);
        }
        if remove_mods && mods_dir.exists() {
            fs::remove_dir_all(&mods_dir)
                .with_context(|| format!("Failed to remove {}", mods_dir.display()))?;
        }
    }
    Ok(())
}

pub fn rewrite_to_pages_mirror(url: &str) -> Option<String> {
    const RAW_PREFIX: &str = "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/";
    let rest = url.strip_prefix(RAW_PREFIX)?;
    let clean = rest.split('?').next().unwrap_or(rest);
    Some(format!("https://kolbenlp.gitlab.io/WorkshopTLDMods/{clean}"))
}

pub fn download_bytes_with_progress<F>(
    client: &reqwest::blocking::Client,
    url: &str,
    mut on_progress: F,
) -> Result<Vec<u8>>
where
    F: FnMut(Option<f64>),
{
    if let Some(mirror) = rewrite_to_pages_mirror(url) {
        if let Ok(bytes) = download_bytes_single(client, &mirror, &mut on_progress) {
            return Ok(bytes);
        }
    }
    download_bytes_single(client, url, &mut on_progress)
}

fn download_bytes_single<F>(
    client: &reqwest::blocking::Client,
    url: &str,
    on_progress: &mut F,
) -> Result<Vec<u8>>
where
    F: FnMut(Option<f64>),
{
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("Unsupported URL scheme: {url}");
    }
    let mut resp = client
        .get(url)
        .send()
        .with_context(|| format!("GET {url} failed"))?
        .error_for_status()
        .with_context(|| format!("HTTP error from {url}"))?;

    let total = resp.content_length();
    if let Some(t) = total {
        if t as usize > MAX_DOWNLOAD_BYTES {
            bail!("Remote file exceeds maximum download size ({t} bytes)");
        }
    }
    let cap = total
        .map(|t| (t as usize).min(1024 * 1024))
        .unwrap_or(0);
    let mut buf = Vec::with_capacity(cap);
    let mut chunk = [0u8; 32 * 1024];
    let mut downloaded = 0u64;

    loop {
        let n = resp.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        if buf.len() + n > MAX_DOWNLOAD_BYTES {
            bail!("Download exceeded maximum allowed size");
        }
        buf.extend_from_slice(&chunk[..n]);
        downloaded += n as u64;
        if let Some(t) = total.filter(|&t| t > 0) {
            on_progress(Some((downloaded as f64 / t as f64).clamp(0.0, 1.0)));
        } else {
            on_progress(None);
        }
    }
    Ok(buf)
}

fn download_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    download_bytes_with_progress(client, url, |_| {})
}

fn download_to_file(client: &reqwest::blocking::Client, url: &str, dest: &Path) -> Result<()> {
    let bytes = download_bytes(client, url)?;
    fs::write(dest, &bytes).with_context(|| format!("Failed to write {}", dest.display()))?;
    Ok(())
}
