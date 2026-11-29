use crate::core::patcher::download_bytes_with_progress;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub const URL_MODLIST: &str = "https://kolbenlp.gitlab.io/WorkshopTLDMods/modlist_3.json";
pub const URL_MODPACK_LIST: &str =
    "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Modpacks/modlist_3.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModListResponse {
    #[serde(rename = "Mods", default)]
    pub mods: Vec<WorkshopMod>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WorkshopMod {
    #[serde(rename = "Name", default)]
    pub name: String,
    #[serde(rename = "Version", default)]
    pub version: String,
    #[serde(rename = "Author", default)]
    pub author: String,
    #[serde(rename = "Description", default)]
    pub description: String,
    #[serde(rename = "Date", default)]
    pub date: String,
    #[serde(rename = "Link", default)]
    pub link: String,
    #[serde(rename = "PictureLink", default)]
    pub picture_link: String,
    #[serde(rename = "FileName", default)]
    pub file_name: String,
    #[serde(rename = "Category", default)]
    pub category: String,
    #[serde(rename = "Changelog", default)]
    pub changelog: String,
    #[serde(rename = "Dependency", default)]
    pub dependency: String,
}

impl WorkshopMod {
    pub fn normalized_category(&self) -> &str {
        let cat = self.category.trim();
        if cat.is_empty() {
            "Uncategorized"
        } else {
            cat
        }
    }

    pub fn dependencies(&self) -> Vec<String> {
        self.dependency
            .split([',', ';'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }
}

pub fn build_http_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!(
            "TLD-Linux/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/Qyzom/TLD-Linux)"
        ))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .context("Failed to initialize HTTP client")
}

pub fn fetch_mods(client: &reqwest::blocking::Client, cache_dir: Option<&Path>) -> Result<Vec<WorkshopMod>> {
    fetch_list(client, URL_MODLIST, cache_dir.map(|d| d.join("modlist_3.json")))
}

pub fn fetch_modpacks(
    client: &reqwest::blocking::Client,
    cache_dir: Option<&Path>,
) -> Result<Vec<WorkshopMod>> {
    fetch_list(
        client,
        URL_MODPACK_LIST,
        cache_dir.map(|d| d.join("modpacks_3.json")),
    )
}

fn fetch_list(
    client: &reqwest::blocking::Client,
    url: &str,
    cache_file: Option<std::path::PathBuf>,
) -> Result<Vec<WorkshopMod>> {
    match download_bytes_with_progress(client, url, |_| {}) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let parsed = parse_modlist_json(&text)?;
            if let Some(path) = cache_file {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(path, &text);
            }
            Ok(parsed)
        }
        Err(err) => {
            if let Some(path) = cache_file {
                if path.exists() {
                    if let Ok(cached) = fs::read_to_string(&path) {
                        if let Ok(parsed) = parse_modlist_json(&cached) {
                            return Ok(parsed);
                        }
                    }
                }
            }
            Err(err).with_context(|| format!("Failed to fetch mod list from {url}"))
        }
    }
}

pub fn parse_modlist_json(raw: &str) -> Result<Vec<WorkshopMod>> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    let list: ModListResponse =
        serde_json::from_str(trimmed).context("Failed to deserialize modlist JSON")?;
    Ok(list.mods)
}

pub fn collect_categories(mods: &[WorkshopMod]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for m in mods {
        set.insert(m.normalized_category().to_string());
    }
    let mut cats = vec!["All".to_string()];
    cats.extend(set);
    cats
}

pub fn fetch_image_cached(
    client: &reqwest::blocking::Client,
    url: &str,
    cache_dir: Option<&Path>,
) -> Result<Vec<u8>> {
    if url.trim().is_empty() {
        anyhow::bail!("Empty image URL");
    }
    let cache_key = format!("{:x}.img", fnv1a_64(url.as_bytes()));
    if let Some(dir) = cache_dir {
        let p = dir.join("images").join(&cache_key);
        if p.exists() {
            if let Ok(bytes) = fs::read(&p) {
                return Ok(bytes);
            }
        }
    }

    let bytes = download_bytes_with_progress(client, url, |_| {})?;

    if let Some(dir) = cache_dir {
        let img_dir = dir.join("images");
        if fs::create_dir_all(&img_dir).is_ok() {
            let _ = fs::write(img_dir.join(&cache_key), &bytes);
        }
    }

    Ok(bytes)
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
