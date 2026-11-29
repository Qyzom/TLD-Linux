use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstalledModRecord {
    pub file_name: String,
    pub name: String,
    pub version: String,
    pub installed_at: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub steam_path: Option<PathBuf>,
    pub game_path: Option<PathBuf>,
    pub prefix_user_path: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub check_mod_updates: bool,
    #[serde(default = "default_true")]
    pub show_modpacks_tab: bool,
    #[serde(default)]
    pub installed_mods: HashMap<String, InstalledModRecord>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            steam_path: None,
            game_path: None,
            prefix_user_path: None,
            check_mod_updates: true,
            show_modpacks_tab: true,
            installed_mods: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn default_config_dir() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io.github.qyzom", "Qyzom", "tld-linux")
            .context("Failed to determine XDG config directory")?;
        Ok(dirs.config_dir().to_path_buf())
    }

    pub fn default_cache_dir() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io.github.qyzom", "Qyzom", "tld-linux")
            .context("Failed to determine XDG cache directory")?;
        Ok(dirs.cache_dir().to_path_buf())
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config at {}", path.display()))?;
        let cfg: Self = serde_json::from_str(&raw)
            .with_context(|| format!("Failed to parse config at {}", path.display()))?;
        Ok(cfg)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config dir {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, json)
            .with_context(|| format!("Failed to write temp config at {}", tmp_path.display()))?;
        fs::rename(&tmp_path, path)
            .with_context(|| format!("Failed to commit config at {}", path.display()))?;
        Ok(())
    }

    pub fn load() -> Result<Self> {
        let dir = Self::default_config_dir()?;
        Self::load_from(&dir.join("config.json"))
    }

    pub fn save(&self) -> Result<()> {
        let dir = Self::default_config_dir()?;
        self.save_to(&dir.join("config.json"))
    }
}
