use keyvalues_parser::{Value, Vdf};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TLD_APP_ID: &str = "1017180";
pub const RECOMMENDED_LAUNCH_OPTIONS: &str = r#"WINEDLLOVERRIDES="winhttp=n,b" %command%"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamInstallKind {
    Native,
    Flatpak,
    Snap,
    Custom,
}

impl SteamInstallKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Native Steam",
            Self::Flatpak => "Flatpak Steam",
            Self::Snap => "Snap Steam",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SteamDiscovery {
    pub steam_root: Option<PathBuf>,
    pub steam_kind: Option<SteamInstallKind>,
    pub game_path: Option<PathBuf>,
    pub prefix_user_path: Option<PathBuf>,
    pub prefix_exists: bool,
    pub launch_options_ok: Option<bool>,
    pub branch: Option<String>,
}

impl SteamDiscovery {
    pub fn is_non_vanilla_branch(&self) -> bool {
        match self.branch.as_deref() {
            Some(b) => {
                let t = b.trim();
                !t.is_empty() && !t.eq_ignore_ascii_case("public")
            }
            None => false,
        }
    }
}

pub fn candidate_steam_roots() -> Vec<(PathBuf, SteamInstallKind)> {
    let mut roots = Vec::new();
    let home = env::var_os("HOME").map(PathBuf::from);
    let xdg_data = env::var_os("XDG_DATA_HOME").map(PathBuf::from);

    if let Some(data) = xdg_data {
        roots.push((data.join("Steam"), SteamInstallKind::Native));
    }
    if let Some(ref h) = home {
        roots.push((h.join(".local/share/Steam"), SteamInstallKind::Native));
        roots.push((h.join(".steam/steam"), SteamInstallKind::Native));
        roots.push((h.join(".steam/root"), SteamInstallKind::Native));
        roots.push((
            h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            SteamInstallKind::Flatpak,
        ));
        roots.push((
            h.join("snap/steam/common/.local/share/Steam"),
            SteamInstallKind::Snap,
        ));
    }

    let mut deduped = Vec::new();
    for (p, kind) in roots {
        if let Ok(canon) = fs::canonicalize(&p) {
            if !deduped.iter().any(|(ep, _)| ep == &canon) {
                deduped.push((canon, kind));
            }
        }
    }
    deduped
}

fn parse_vdf(input: &str) -> Option<Vdf<'_>> {
    keyvalues_parser::parse(input).ok().map(Vdf::from)
}

pub fn parse_library_folders(vdf_content: &str) -> Vec<PathBuf> {
    let Some(vdf) = parse_vdf(vdf_content) else {
        return Vec::new();
    };
    let Some(obj) = vdf.value.get_obj() else {
        return Vec::new();
    };

    let mut libraries = Vec::new();
    for (key, values) in obj.iter() {
        if !key.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        for val in values {
            match val {
                Value::Obj(entry) => {
                    if let Some(path_vals) = entry.get("path") {
                        for pv in path_vals {
                            if let Some(s) = pv.get_str() {
                                let p = PathBuf::from(s);
                                if !libraries.contains(&p) {
                                    libraries.push(p);
                                }
                            }
                        }
                    }
                }
                Value::Str(s) => {
                    let p = PathBuf::from(s.as_ref());
                    if !libraries.contains(&p) {
                        libraries.push(p);
                    }
                }
            }
        }
    }
    libraries
}

pub fn parse_appmanifest_installdir(acf_content: &str) -> Option<String> {
    let vdf = parse_vdf(acf_content)?;
    let obj = vdf.value.get_obj()?;
    let vals = obj.get("installdir")?;
    vals.first().and_then(|v| v.get_str()).map(str::to_string)
}

pub fn parse_appmanifest_beta_key(acf_content: &str) -> Option<String> {
    let vdf = parse_vdf(acf_content)?;
    let obj = vdf.value.get_obj()?;
    let user_cfg = obj.get("UserConfig")?.first()?.get_obj()?;
    let beta = user_cfg.get("BetaKey")?.first()?.get_str()?;
    Some(beta.to_string())
}

pub fn find_tld_in_steam_root(steam_root: &Path) -> Option<(PathBuf, PathBuf, Option<String>)> {
    let mut search_libs = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps/libraryfolders.vdf");
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        for lib in parse_library_folders(&content) {
            if !search_libs.contains(&lib) {
                search_libs.push(lib);
            }
        }
    }

    for lib in search_libs {
        let steamapps = lib.join("steamapps");
        let manifest = steamapps.join(format!("appmanifest_{TLD_APP_ID}.acf"));
        if manifest.exists() {
            if let Ok(acf) = fs::read_to_string(&manifest) {
                let beta_key = parse_appmanifest_beta_key(&acf);
                if let Some(installdir) = parse_appmanifest_installdir(&acf) {
                    let game_dir = steamapps.join("common").join(installdir);
                    if game_dir.join("TheLongDrive.exe").exists()
                        || game_dir.join("TheLongDrive_Data").exists()
                    {
                        let prefix_user = steamapps
                            .join("compatdata")
                            .join(TLD_APP_ID)
                            .join("pfx/drive_c/users/steamuser/Documents/TheLongDrive");
                        return Some((game_dir, prefix_user, beta_key));
                    }
                }
            }
        }

        // Fallback: standard folder name even without manifest
        let fallback_game = steamapps.join("common/The Long Drive");
        if fallback_game.join("TheLongDrive.exe").exists() {
            let prefix_user = steamapps
                .join("compatdata")
                .join(TLD_APP_ID)
                .join("pfx/drive_c/users/steamuser/Documents/TheLongDrive");
            return Some((fallback_game, prefix_user, None));
        }
    }

    None
}

pub fn check_launch_options(steam_root: &Path) -> Option<bool> {
    let userdata = steam_root.join("userdata");
    let entries = fs::read_dir(userdata).ok()?;
    let mut found_any_config = false;

    for entry in entries.flatten() {
        let cfg_path = entry.path().join("config/localconfig.vdf");
        if !cfg_path.exists() {
            continue;
        }
        found_any_config = true;
        if let Ok(content) = fs::read_to_string(&cfg_path) {
            if has_winhttp_launch_option(&content) {
                return Some(true);
            }
        }
    }

    if found_any_config {
        Some(false)
    } else {
        None
    }
}

pub fn has_winhttp_launch_option(localconfig_content: &str) -> bool {
    let Some(vdf) = parse_vdf(localconfig_content) else {
        return false;
    };
    find_app_launch_options(&vdf.value, TLD_APP_ID)
        .map(|opts| opts.contains("WINEDLLOVERRIDES") && opts.contains("winhttp"))
        .unwrap_or(false)
}

fn find_app_launch_options<'a>(val: &'a Value<'a>, app_id: &str) -> Option<&'a str> {
    let obj = val.get_obj()?;
    for (k, vs) in obj.iter() {
        if k.as_ref() == app_id {
            for v in vs {
                if let Some(app_obj) = v.get_obj() {
                    if let Some(lo) = app_obj
                        .get("LaunchOptions")
                        .and_then(|l| l.first())
                        .and_then(|l| l.get_str())
                    {
                        return Some(lo);
                    }
                }
            }
        }
        for v in vs {
            if let Some(found) = find_app_launch_options(v, app_id) {
                return Some(found);
            }
        }
    }
    None
}

pub fn discover_environment(
    override_steam: Option<&Path>,
    override_game: Option<&Path>,
    override_prefix_user: Option<&Path>,
) -> SteamDiscovery {
    let mut result = SteamDiscovery::default();

    if let Some(custom_steam) = override_steam {
        if custom_steam.exists() {
            result.steam_root = Some(custom_steam.to_path_buf());
            result.steam_kind = Some(detect_kind_from_path(custom_steam));
            if let Some((game, prefix, branch)) = find_tld_in_steam_root(custom_steam) {
                result.game_path = Some(game);
                result.prefix_user_path = Some(prefix);
                result.branch = branch;
            }
            result.launch_options_ok = check_launch_options(custom_steam);
        }
    }

    if result.game_path.is_none() {
        for (root, kind) in candidate_steam_roots() {
            if result.steam_root.is_none() {
                result.steam_root = Some(root.clone());
                result.steam_kind = Some(kind);
                result.launch_options_ok = check_launch_options(&root);
            }
            if let Some((game, prefix, branch)) = find_tld_in_steam_root(&root) {
                result.steam_root = Some(root.clone());
                result.steam_kind = Some(kind);
                result.game_path = Some(game);
                result.prefix_user_path = Some(prefix);
                result.branch = branch;
                result.launch_options_ok = check_launch_options(&root);
                break;
            }
        }
    }

    if let Some(custom_game) = override_game {
        if custom_game.exists() {
            result.game_path = Some(custom_game.to_path_buf());
        }
    }

    if let Some(custom_prefix) = override_prefix_user {
        result.prefix_user_path = Some(custom_prefix.to_path_buf());
    }

    if let Some(ref prefix) = result.prefix_user_path {
        // Check either the Documents/TheLongDrive folder itself or the parent pfx/drive_c
        result.prefix_exists = prefix.exists()
            || prefix
                .parent()
                .and_then(|p| p.parent())
                .map(|drive_c| drive_c.exists())
                .unwrap_or(false);
    }

    result
}

fn detect_kind_from_path(path: &Path) -> SteamInstallKind {
    let s = path.to_string_lossy();
    if s.contains("com.valvesoftware.Steam") {
        SteamInstallKind::Flatpak
    } else if s.contains("/snap/steam") {
        SteamInstallKind::Snap
    } else {
        SteamInstallKind::Native
    }
}

pub fn launch_game(kind: Option<SteamInstallKind>) -> anyhow::Result<()> {
    let uri = format!("steam://rungameid/{TLD_APP_ID}");
    match kind {
        Some(SteamInstallKind::Flatpak) => {
            Command::new("flatpak")
                .args(["run", "com.valvesoftware.Steam", &uri])
                .spawn()?;
        }
        _ => {
            if Command::new("xdg-open").arg(&uri).spawn().is_err() {
                Command::new("steam").arg(&uri).spawn()?;
            }
        }
    }
    Ok(())
}

pub fn find_tld_pids() -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut pids = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        let Ok(pid) = s.parse::<u32>() else {
            continue;
        };
        let cmd_path = entry.path().join("cmdline");
        if let Ok(bytes) = fs::read(&cmd_path) {
            let text = String::from_utf8_lossy(&bytes);
            if text.contains("TheLongDrive.exe") {
                pids.push(pid);
            }
        }
    }
    pids
}

pub fn is_tld_running() -> bool {
    !find_tld_pids().is_empty()
}

pub fn stop_tld_game() -> anyhow::Result<()> {
    let pids = find_tld_pids();
    for pid in pids {
        let status = Command::new("kill").arg(pid.to_string()).status()?;
        if !status.success() {
            anyhow::bail!("kill {pid} exited with status {status}");
        }
    }
    Ok(())
}
