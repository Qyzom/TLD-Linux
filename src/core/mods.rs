use crate::core::config::{AppConfig, InstalledModRecord};
use crate::core::patcher::{download_bytes_with_progress, safe_extract_zip};
use crate::core::workshop::WorkshopMod;
use anyhow::{bail, Context, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LocalModpack {
    pub file_name: String,
    pub name: String,
    pub mods: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct InstalledModEntry {
    pub file_name: String,
    pub actual_path: PathBuf,
    pub enabled: bool,
    pub display_name: String,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub size_bytes: u64,
    pub is_local_only: bool,
}

pub fn mods_dir(prefix_user_path: &Path) -> PathBuf {
    prefix_user_path.join("Mods")
}

pub fn modpacks_dir(prefix_user_path: &Path) -> PathBuf {
    prefix_user_path.join("Modpacks")
}

pub fn canonical_dll_name(raw_name: &str) -> Option<String> {
    if let Some(stripped) = raw_name.strip_suffix(".disabled") {
        if stripped.to_ascii_lowercase().ends_with(".dll") {
            return Some(stripped.to_string());
        }
        return None;
    }
    if raw_name.to_ascii_lowercase().ends_with(".dll") {
        return Some(raw_name.to_string());
    }
    None
}

pub fn scan_installed_mods(
    prefix_user_path: &Path,
    config: &AppConfig,
    catalog: &[WorkshopMod],
) -> Vec<InstalledModEntry> {
    let dir = mods_dir(prefix_user_path);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(raw_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(canon) = canonical_dll_name(raw_name) else {
            continue;
        };

        let enabled = !raw_name.ends_with(".disabled");
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);

        let record = config
            .installed_mods
            .get(&canon)
            .or_else(|| {
                config
                    .installed_mods
                    .values()
                    .find(|r| r.file_name.eq_ignore_ascii_case(&canon))
            });

        let catalog_match = catalog.iter().find(|m| {
            m.file_name.eq_ignore_ascii_case(&canon)
                || Path::new(&m.file_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|stem| {
                        Path::new(&canon)
                            .file_stem()
                            .and_then(|cs| cs.to_str())
                            .map(|cs| cs.eq_ignore_ascii_case(stem))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false)
        });

        let display_name = record
            .map(|r| r.name.clone())
            .or_else(|| catalog_match.map(|m| m.name.clone()))
            .unwrap_or_else(|| {
                Path::new(&canon)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&canon)
                    .to_string()
            });

        let installed_version = record.map(|r| r.version.clone());
        let latest_version = catalog_match.map(|m| m.version.clone());
        let update_available = if config.check_mod_updates {
            match (&installed_version, &latest_version) {
                (Some(inst), Some(lat)) => !inst.is_empty() && !lat.is_empty() && inst != lat,
                _ => false,
            }
        } else {
            false
        };

        result.push(InstalledModEntry {
            file_name: canon,
            actual_path: path,
            enabled,
            display_name,
            installed_version,
            latest_version,
            update_available,
            size_bytes,
            is_local_only: catalog_match.is_none(),
        });
    }

    result.sort_by_key(|a| a.display_name.to_lowercase());
    result
}

pub fn set_mod_enabled(
    actual_path: &Path,
    enabled: bool,
    config: &mut AppConfig,
) -> Result<PathBuf> {
    let Some(raw_name) = actual_path.file_name().and_then(|n| n.to_str()) else {
        bail!("Invalid mod path: {}", actual_path.display());
    };
    let Some(canon) = canonical_dll_name(raw_name) else {
        bail!("Not a valid mod DLL file: {}", raw_name);
    };
    let parent = actual_path
        .parent()
        .context("Mod path has no parent directory")?;

    let target_name = if enabled {
        canon.clone()
    } else {
        format!("{canon}.disabled")
    };
    let target_path = parent.join(target_name);

    if actual_path != target_path {
        if target_path.exists() {
            fs::remove_file(&target_path)?;
        }
        fs::rename(actual_path, &target_path).with_context(|| {
            format!(
                "Failed to rename {} to {}",
                actual_path.display(),
                target_path.display()
            )
        })?;
    }

    if let Some(rec) = config.installed_mods.get_mut(&canon) {
        rec.enabled = enabled;
    }
    Ok(target_path)
}

pub fn remove_mod(actual_path: &Path, config: &mut AppConfig) -> Result<()> {
    if let Some(raw_name) = actual_path.file_name().and_then(|n| n.to_str()) {
        if let Some(canon) = canonical_dll_name(raw_name) {
            config.installed_mods.remove(&canon);
        }
    }
    if actual_path.exists() {
        fs::remove_file(actual_path)
            .with_context(|| format!("Failed to remove {}", actual_path.display()))?;
    }
    Ok(())
}

pub fn install_workshop_mod(
    client: &reqwest::blocking::Client,
    mod_item: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
) -> Result<Vec<String>> {
    install_workshop_mod_with_progress(client, mod_item, prefix_user_path, config, catalog, |_| {})
}

pub fn install_workshop_mod_with_progress<F>(
    client: &reqwest::blocking::Client,
    mod_item: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    mut on_progress: F,
) -> Result<Vec<String>>
where
    F: FnMut(Option<f64>),
{
    let mut visited = HashSet::new();
    install_workshop_mod_recursive(
        client,
        mod_item,
        prefix_user_path,
        config,
        catalog,
        &mut visited,
        &mut on_progress,
    )
}

fn install_workshop_mod_recursive(
    client: &reqwest::blocking::Client,
    mod_item: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    visited: &mut HashSet<String>,
    on_progress: &mut dyn FnMut(Option<f64>),
) -> Result<Vec<String>> {
    let key = if mod_item.file_name.trim().is_empty() {
        mod_item.name.to_lowercase()
    } else {
        mod_item.file_name.to_lowercase()
    };
    if !visited.insert(key) {
        return Ok(Vec::new());
    }

    let mut installed_names = Vec::new();
    for dep in mod_item.dependencies() {
        if let Some(dep_mod) = catalog.iter().find(|m| {
            m.name.eq_ignore_ascii_case(&dep) || m.file_name.eq_ignore_ascii_case(&dep)
        }) {
            let mut sub = install_workshop_mod_recursive(
                client,
                dep_mod,
                prefix_user_path,
                config,
                catalog,
                visited,
                on_progress,
            )?;
            installed_names.append(&mut sub);
        }
    }

    if mod_item.link.trim().is_empty() {
        bail!("Mod '{}' has no download link", mod_item.name);
    }

    let dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&dir)?;

    let bytes = download_bytes_with_progress(client, &mod_item.link, on_progress)
        .with_context(|| format!("Failed to download {}", mod_item.name))?;

    let file_name = sanitized_file_name(&mod_item.file_name, &mod_item.link)?;
    let lower = file_name.to_ascii_lowercase();

    if lower.ends_with(".zip") {
        let extracted = safe_extract_zip(&bytes, &dir)?;
        for path in extracted {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(".dll") {
                    let disabled_path = dir.join(format!("{name}.disabled"));
                    if disabled_path.exists() {
                        let _ = fs::remove_file(disabled_path);
                    }
                    config.installed_mods.insert(
                        name.to_string(),
                        InstalledModRecord {
                            file_name: name.to_string(),
                            name: mod_item.name.clone(),
                            version: mod_item.version.clone(),
                            installed_at: chrono::Utc::now().to_rfc3339(),
                            enabled: true,
                        },
                    );
                }
            }
        }
    } else {
        // Remove disabled counterpart if updating/reinstalling
        let disabled_path = dir.join(format!("{file_name}.disabled"));
        if disabled_path.exists() {
            let _ = fs::remove_file(disabled_path);
        }
        let dest = dir.join(&file_name);
        fs::write(&dest, &bytes)
            .with_context(|| format!("Failed to write {}", dest.display()))?;
        config.installed_mods.insert(
            file_name.clone(),
            InstalledModRecord {
                file_name,
                name: mod_item.name.clone(),
                version: mod_item.version.clone(),
                installed_at: chrono::Utc::now().to_rfc3339(),
                enabled: true,
            },
        );
    }

    installed_names.push(mod_item.name.clone());
    Ok(installed_names)
}

pub fn install_local_mod(
    source_path: &Path,
    prefix_user_path: &Path,
    config: &mut AppConfig,
) -> Result<String> {
    let dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&dir)?;

    let file_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid local mod filename")?
        .to_string();
    let lower = file_name.to_ascii_lowercase();

    if lower.ends_with(".zip") {
        let bytes = fs::read(source_path)?;
        let extracted = safe_extract_zip(&bytes, &dir)?;
        for path in extracted {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(".dll") {
                    let disabled_path = dir.join(format!("{name}.disabled"));
                    if disabled_path.exists() {
                        let _ = fs::remove_file(disabled_path);
                    }
                    config.installed_mods.insert(
                        name.to_string(),
                        InstalledModRecord {
                            file_name: name.to_string(),
                            name: Path::new(name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(name)
                                .to_string(),
                            version: "local".to_string(),
                            installed_at: chrono::Utc::now().to_rfc3339(),
                            enabled: true,
                        },
                    );
                }
            }
        }
        Ok(file_name)
    } else if lower.ends_with(".dll") {
        let disabled_path = dir.join(format!("{file_name}.disabled"));
        if disabled_path.exists() {
            let _ = fs::remove_file(disabled_path);
        }
        let dest = dir.join(&file_name);
        fs::copy(source_path, &dest)?;
        config.installed_mods.insert(
            file_name.clone(),
            InstalledModRecord {
                file_name: file_name.clone(),
                name: source_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&file_name)
                    .to_string(),
                version: "local".to_string(),
                installed_at: chrono::Utc::now().to_rfc3339(),
                enabled: true,
            },
        );
        Ok(file_name)
    } else {
        bail!("Unsupported file type: {file_name}. Expected .dll or .zip");
    }
}

pub fn parse_modpack_txt(raw: &str) -> Vec<String> {
    raw.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

pub fn list_local_modpacks(prefix_user_path: &Path) -> Vec<LocalModpack> {
    let dir = modpacks_dir(prefix_user_path);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut packs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !fname.to_ascii_lowercase().ends_with(".txt") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let mods = parse_modpack_txt(&raw);
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(fname)
            .to_string();
        packs.push(LocalModpack {
            file_name: fname.to_string(),
            name,
            mods,
        });
    }
    packs.sort_by_key(|p| p.name.to_lowercase());
    packs
}

pub fn save_local_modpack(
    prefix_user_path: &Path,
    name_or_file: &str,
    mods: &[String],
) -> Result<PathBuf> {
    let dir = modpacks_dir(prefix_user_path);
    fs::create_dir_all(&dir)?;
    let clean = sanitize_folder_name(name_or_file.trim_end_matches(".txt"));
    let file_name = format!("{clean}.txt");
    let dest = dir.join(&file_name);
    fs::write(&dest, mods.join("\n") + "\n")?;
    Ok(dest)
}

pub fn delete_local_modpack(prefix_user_path: &Path, file_name: &str) -> Result<()> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == ".."
        || trimmed == "."
    {
        bail!("Invalid modpack filename: {file_name}");
    }
    let clean = Path::new(trimmed)
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid modpack filename")?;
    if clean != trimmed {
        bail!("Invalid modpack filename: {file_name}");
    }
    let path = modpacks_dir(prefix_user_path).join(clean);
    if path.exists() {
        fs::remove_file(&path)?;
    }
    Ok(())
}

pub fn install_modpack<F>(
    client: &reqwest::blocking::Client,
    modpack: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    mut on_progress: F,
) -> Result<(usize, Vec<String>)>
where
    F: FnMut(f64, &str),
{
    if modpack.link.trim().is_empty() {
        bail!("Modpack '{}' has no download link", modpack.name);
    }

    on_progress(0.05, "Downloading modpack manifest...");
    let bytes = download_bytes_with_progress(client, &modpack.link, |_| {})?;

    let mp_dir = modpacks_dir(prefix_user_path);
    let m_dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&mp_dir)?;
    fs::create_dir_all(&m_dir)?;

    let is_zip = bytes.starts_with(b"PK")
        || modpack.file_name.to_ascii_lowercase().ends_with(".zip");

    if is_zip {
        let pack_dir = mp_dir.join(sanitize_folder_name(&modpack.name));
        let extracted = safe_extract_zip(&bytes, &pack_dir)?;
        let mut copied_dlls = 0usize;
        for path in &extracted {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(".dll") {
                    let disabled_path = m_dir.join(format!("{name}.disabled"));
                    if disabled_path.exists() {
                        let _ = fs::remove_file(disabled_path);
                    }
                    let dest = m_dir.join(name);
                    fs::copy(path, &dest)?;
                    config.installed_mods.insert(
                        name.to_string(),
                        InstalledModRecord {
                            file_name: name.to_string(),
                            name: Path::new(name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(name)
                                .to_string(),
                            version: modpack.version.clone(),
                            installed_at: chrono::Utc::now().to_rfc3339(),
                            enabled: true,
                        },
                    );
                    copied_dlls += 1;
                }
            }
        }
        on_progress(1.0, "Done");
        return Ok((copied_dlls, Vec::new()));
    }

    // Standard .txt modpack manifest (one .dll filename per line)
    let raw = String::from_utf8_lossy(&bytes).into_owned();
    let target_name = format!("{}.txt", sanitize_folder_name(&modpack.name));
    let mod_files = parse_modpack_txt(&raw);
    let (count, missing, actual_dlls) =
        apply_mod_list_inner(client, &mod_files, prefix_user_path, config, catalog, on_progress)?;

    let mut saved_list = actual_dlls;
    for m in &missing {
        if !saved_list.iter().any(|x| x.eq_ignore_ascii_case(m)) {
            saved_list.push(m.clone());
        }
    }
    fs::write(mp_dir.join(&target_name), saved_list.join("\n") + "\n")?;
    Ok((count, missing))
}

pub fn apply_mod_list<F>(
    client: &reqwest::blocking::Client,
    mod_files: &[String],
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    on_progress: F,
) -> Result<(usize, Vec<String>)>
where
    F: FnMut(f64, &str),
{
    let (count, missing, _) =
        apply_mod_list_inner(client, mod_files, prefix_user_path, config, catalog, on_progress)?;
    Ok((count, missing))
}

fn apply_mod_list_inner<F>(
    client: &reqwest::blocking::Client,
    mod_files: &[String],
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    mut on_progress: F,
) -> Result<(usize, Vec<String>, Vec<String>)>
where
    F: FnMut(f64, &str),
{
    let m_dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&m_dir)?;

    // Disable any currently enabled mods that are NOT in the modpack
    let desired: HashSet<String> = mod_files.iter().map(|s| s.to_ascii_lowercase()).collect();
    if let Ok(entries) = fs::read_dir(&m_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(raw_name) = path.file_name().and_then(|n| n.to_str()) {
                if !raw_name.ends_with(".disabled")
                    && raw_name.to_ascii_lowercase().ends_with(".dll")
                    && !desired.contains(&raw_name.to_ascii_lowercase())
                {
                    let _ = set_mod_enabled(&path, false, config);
                }
            }
        }
    }

    let total = mod_files.len().max(1);
    let mut installed_count = 0usize;
    let mut missing = Vec::new();
    let mut actual_dlls = Vec::new();

    for (idx, file_entry) in mod_files.iter().enumerate() {
        let frac = (idx as f64 + 0.5) / total as f64;
        on_progress(frac, file_entry);

        let disabled = m_dir.join(format!("{file_entry}.disabled"));
        let enabled = m_dir.join(file_entry);
        if enabled.exists() {
            installed_count += 1;
            actual_dlls.push(file_entry.clone());
            continue;
        }
        if disabled.exists() {
            let _ = set_mod_enabled(&disabled, true, config);
            installed_count += 1;
            actual_dlls.push(file_entry.clone());
            continue;
        }

        let stem = Path::new(file_entry)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_entry);

        if let Some(wm) = catalog.iter().find(|m| {
            m.file_name.eq_ignore_ascii_case(file_entry)
                || Path::new(&m.file_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case(stem))
                    .unwrap_or(false)
                || m.name.eq_ignore_ascii_case(stem)
        }) {
            let before: HashSet<String> = config.installed_mods.keys().cloned().collect();
            if install_workshop_mod(client, wm, prefix_user_path, config, catalog).is_ok() {
                installed_count += 1;
                let mut added_any = false;
                for k in config.installed_mods.keys() {
                    if !before.contains(k) {
                        actual_dlls.push(k.clone());
                        added_any = true;
                    }
                }
                if !added_any {
                    actual_dlls.push(file_entry.clone());
                }
            } else {
                missing.push(file_entry.clone());
            }
        } else {
            missing.push(file_entry.clone());
        }
    }

    on_progress(1.0, "Done");
    Ok((installed_count, missing, actual_dlls))
}

fn sanitized_file_name(file_name: &str, link: &str) -> Result<String> {
    let candidate = if !file_name.trim().is_empty() {
        file_name.trim()
    } else {
        let last = link.rsplit('/').next().unwrap_or("mod.dll");
        last.split('?').next().unwrap_or("mod.dll")
    };
    let base = Path::new(candidate)
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid mod filename")?;
    if base.is_empty() || base == "." || base == ".." {
        bail!("Invalid mod filename: {candidate}");
    }
    Ok(base.to_string())
}

fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Modpack".to_string()
    } else {
        trimmed.to_string()
    }
}
