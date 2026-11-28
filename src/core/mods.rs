use crate::core::config::{AppConfig, InstalledModRecord};
use crate::core::patcher::safe_extract_zip;
use crate::core::workshop::WorkshopMod;
use anyhow::{bail, Context, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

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
        let update_available = match (&installed_version, &latest_version) {
            (Some(inst), Some(lat)) => !inst.is_empty() && !lat.is_empty() && inst != lat,
            _ => false,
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
    let mut visited = HashSet::new();
    install_workshop_mod_recursive(
        client,
        mod_item,
        prefix_user_path,
        config,
        catalog,
        &mut visited,
    )
}

fn install_workshop_mod_recursive(
    client: &reqwest::blocking::Client,
    mod_item: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
    catalog: &[WorkshopMod],
    visited: &mut HashSet<String>,
) -> Result<Vec<String>> {
    let key = mod_item.file_name.to_lowercase();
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
            )?;
            installed_names.append(&mut sub);
        }
    }

    if mod_item.link.trim().is_empty() {
        bail!("Mod '{}' has no download link", mod_item.name);
    }

    let dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&dir)?;

    let bytes = client
        .get(&mod_item.link)
        .send()
        .with_context(|| format!("Failed to download {}", mod_item.name))?
        .error_for_status()?
        .bytes()?
        .to_vec();

    let file_name = sanitized_file_name(&mod_item.file_name, &mod_item.link)?;
    let lower = file_name.to_ascii_lowercase();

    if lower.ends_with(".zip") {
        let extracted = safe_extract_zip(&bytes, &dir)?;
        for path in extracted {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(".dll") {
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

pub fn install_modpack(
    client: &reqwest::blocking::Client,
    modpack: &WorkshopMod,
    prefix_user_path: &Path,
    config: &mut AppConfig,
) -> Result<usize> {
    if modpack.link.trim().is_empty() {
        bail!("Modpack '{}' has no download link", modpack.name);
    }

    let bytes = client
        .get(&modpack.link)
        .send()?
        .error_for_status()?
        .bytes()?
        .to_vec();

    let pack_dir = modpacks_dir(prefix_user_path).join(sanitize_folder_name(&modpack.name));
    let m_dir = mods_dir(prefix_user_path);
    fs::create_dir_all(&pack_dir)?;
    fs::create_dir_all(&m_dir)?;

    let extracted = safe_extract_zip(&bytes, &pack_dir)?;
    let mut copied_dlls = 0usize;

    for path in &extracted {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.to_ascii_lowercase().ends_with(".dll") {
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

    Ok(copied_dlls)
}

fn sanitized_file_name(file_name: &str, link: &str) -> Result<String> {
    let candidate = if !file_name.trim().is_empty() {
        file_name.trim()
    } else {
        link.rsplit('/').next().unwrap_or("mod.dll")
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
