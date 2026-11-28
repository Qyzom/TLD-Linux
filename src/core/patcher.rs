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
                if !meta.game_version.is_empty() && &meta.game_version != cur {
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

pub fn safe_extract_zip(bytes: &[u8], dest: &Path) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(dest)
        .with_context(|| format!("Failed to create extraction dir {}", dest.display()))?;
    let canon_dest = fs::canonicalize(dest)?;
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).context("Invalid ZIP archive")?;
    let mut extracted = Vec::new();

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
            file.read_to_end(&mut buf)?;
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
        bail!(
            "Managed directory not found at {}. Is this a valid The Long Drive folder?",
            managed.display()
        );
    }

    let mods_dir = prefix_user_path.join("Mods");
    let assets_dir = mods_dir.join("Assets");
    let modpacks_dir = prefix_user_path.join("Modpacks");
    let modpack_dir = prefix_user_path.join("Modpack");
    fs::create_dir_all(&assets_dir)?;
    fs::create_dir_all(&modpacks_dir)?;
    fs::create_dir_all(&modpack_dir)?;

    on_progress("Downloading TLDLoader.dll...");
    download_to_file(client, URL_TLD_LOADER_DLL, &managed.join("TLDLoader.dll"))?;

    on_progress("Downloading 0Harmony.dll...");
    download_to_file(client, URL_HARMONY_DLL, &managed.join("0Harmony.dll"))?;

    on_progress("Downloading Mono.Cecil.dll...");
    download_to_file(client, URL_MONO_CECIL_DLL, &managed.join("Mono.Cecil.dll"))?;

    on_progress("Downloading and extracting TLDPatcher.zip...");
    let patcher_bytes = download_bytes(client, URL_TLD_PATCHER_ZIP)?;
    safe_extract_zip(&patcher_bytes, &assets_dir)?;

    on_progress("Writing Doorstop bootstrapper files...");
    fs::write(managed.join("TLDLoaderBootstrap.dll"), EMBED_BOOTSTRAP_DLL)?;
    fs::write(game_path.join("doorstop_config.ini"), EMBED_DOORSTOP_INI)?;
    fs::write(game_path.join("winhttp.dll"), EMBED_WINHTTP_DLL)?;

    let meta = PatcherMeta {
        game_version: detect_game_version(game_path).unwrap_or_default(),
        installed_at: chrono::Utc::now().to_rfc3339(),
    };
    fs::write(
        mods_dir.join("patcher.tldlinux.json"),
        serde_json::to_string_pretty(&meta)?,
    )?;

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

fn download_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    let resp = client
        .get(url)
        .send()
        .with_context(|| format!("GET {url} failed"))?
        .error_for_status()
        .with_context(|| format!("HTTP error from {url}"))?;
    Ok(resp.bytes()?.to_vec())
}

fn download_to_file(client: &reqwest::blocking::Client, url: &str, dest: &Path) -> Result<()> {
    let bytes = download_bytes(client, url)?;
    fs::write(dest, &bytes).with_context(|| format!("Failed to write {}", dest.display()))?;
    Ok(())
}
