use std::fs;
use std::io::Write;
use tempfile::TempDir;
use tld_linux::core::config::{AppConfig, InstalledModRecord};
use tld_linux::core::mods::{
    canonical_dll_name, delete_local_modpack, file_is_zip_archive, install_local_mod,
    is_zip_archive, link_points_to_zip, list_broken_mods, list_local_modpacks, parse_modpack_txt,
    reload_mods, remove_mod, save_local_modpack, scan_installed_mods, set_mod_enabled,
};
use tld_linux::core::patcher::{
    check_loader_status, detect_game_version, required_loader_files, rewrite_to_pages_mirror,
    safe_extract_zip, LoaderStatus, PatcherMeta,
};
use tld_linux::core::steam::{
    find_tld_in_steam_root, has_winhttp_launch_option, parse_appmanifest_beta_key,
    parse_appmanifest_installdir, parse_library_folders, SteamDiscovery,
};
use tld_linux::core::workshop::{collect_categories, parse_modlist_json};

#[test]
fn test_parse_library_folders_modern_and_legacy() {
    let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "/home/user/.local/share/Steam"
        "label"     ""
    }
    "1"
    {
        "path"      "/mnt/games/SteamLibrary"
    }
}
"#;
    let libs = parse_library_folders(vdf);
    assert_eq!(libs.len(), 2);
    assert_eq!(libs[0].to_string_lossy(), "/home/user/.local/share/Steam");
    assert_eq!(libs[1].to_string_lossy(), "/mnt/games/SteamLibrary");
}

#[test]
fn test_parse_appmanifest_and_find_tld() {
    let tmp = TempDir::new().unwrap();
    let steam_root = tmp.path().join("Steam");
    let lib2 = tmp.path().join("Lib2");
    fs::create_dir_all(steam_root.join("steamapps")).unwrap();
    fs::create_dir_all(lib2.join("steamapps/common/The Long Drive/TheLongDrive_Data")).unwrap();
    fs::write(
        lib2.join("steamapps/common/The Long Drive/TheLongDrive.exe"),
        b"MZ",
    )
    .unwrap();

    let vdf = format!(
        "\"libraryfolders\"\n{{\n  \"0\" {{ \"path\" \"{}\" }}\n  \"1\" {{ \"path\" \"{}\" }}\n}}",
        steam_root.display(),
        lib2.display()
    );
    fs::write(steam_root.join("steamapps/libraryfolders.vdf"), vdf).unwrap();

    let acf = r#"
"AppState"
{
    "appid"         "1017180"
    "name"          "The Long Drive"
    "installdir"    "The Long Drive"
}
"#;
    assert_eq!(
        parse_appmanifest_installdir(acf).as_deref(),
        Some("The Long Drive")
    );
    fs::write(lib2.join("steamapps/appmanifest_1017180.acf"), acf).unwrap();

    let found = find_tld_in_steam_root(&steam_root).expect("should find TLD in second library");
    assert_eq!(found.0, lib2.join("steamapps/common/The Long Drive"));
    assert_eq!(
        found.1,
        lib2.join("steamapps/compatdata/1017180/pfx/drive_c/users/steamuser/Documents/TheLongDrive")
    );
}

#[test]
fn test_has_winhttp_launch_option() {
    let cfg_ok = r#"
"UserLocalConfigStore"
{
    "Software"
    {
        "Valve"
        {
            "Steam"
            {
                "apps"
                {
                    "1017180"
                    {
                        "LaunchOptions" "WINEDLLOVERRIDES=\"winhttp=n,b\" %command%"
                    }
                }
            }
        }
    }
}
"#;
    assert!(has_winhttp_launch_option(cfg_ok));

    let cfg_missing = r#"
"UserLocalConfigStore"
{
    "Software" { "Valve" { "Steam" { "apps" { "1017180" { "LastPlayed" "123" } } } } }
}
"#;
    assert!(!has_winhttp_launch_option(cfg_missing));
}

#[test]
fn test_loader_status_and_game_version() {
    let tmp = TempDir::new().unwrap();
    let game = tmp.path().join("The Long Drive");
    let prefix = tmp.path().join("TheLongDrive");
    fs::create_dir_all(game.join("TheLongDrive_Data/Managed")).unwrap();
    fs::create_dir_all(prefix.join("Mods")).unwrap();
    fs::write(
        game.join("TheLongDrive_Data/news.txt"),
        "Welcome!\nv2024.10.22:\n- Fixes\n",
    )
    .unwrap();

    assert_eq!(detect_game_version(&game).as_deref(), Some("v2024.10.22"));
    assert_eq!(
        check_loader_status(&game, Some(&prefix)),
        LoaderStatus::NotInstalled
    );

    // Partial install -> NeedsRepair
    fs::write(game.join("winhttp.dll"), b"dll").unwrap();
    match check_loader_status(&game, Some(&prefix)) {
        LoaderStatus::NeedsRepair { missing } => {
            assert!(!missing.is_empty());
            assert!(!missing.contains(&"winhttp.dll".to_string()));
        }
        other => panic!("Expected NeedsRepair, got {other:?}"),
    }

    // Complete install
    for (_, p) in required_loader_files(&game) {
        fs::write(p, b"ok").unwrap();
    }
    let meta = PatcherMeta {
        game_version: "v2024.10.22".to_string(),
        installed_at: "2026-01-01T00:00:00Z".to_string(),
    };
    fs::write(
        prefix.join("Mods/patcher.tldlinux.json"),
        serde_json::to_string(&meta).unwrap(),
    )
    .unwrap();

    assert_eq!(
        check_loader_status(&game, Some(&prefix)),
        LoaderStatus::Installed {
            game_version: Some("v2024.10.22".to_string())
        }
    );

    // Game version changed
    fs::write(
        game.join("TheLongDrive_Data/news.txt"),
        "v2025.01.01:\n- Update\n",
    )
    .unwrap();
    assert_eq!(
        check_loader_status(&game, Some(&prefix)),
        LoaderStatus::GameVersionChanged {
            installed_for: "v2024.10.22".to_string(),
            current: "v2025.01.01".to_string(),
        }
    );
}

#[test]
fn test_safe_extract_zip_blocks_zipslip() {
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("../evil.dll", opts).unwrap();
        zw.write_all(b"bad").unwrap();
        zw.finish().unwrap();
    }

    let tmp = TempDir::new().unwrap();
    let res = safe_extract_zip(&buf, tmp.path());
    assert!(res.is_err(), "ZipSlip traversal must be rejected");
}

#[test]
fn test_modlist_json_and_mod_lifecycle() {
    let raw = "\u{feff}{\"Mods\":[{\"Name\":\"Turbo\",\"Version\":\"1.2\",\"Author\":\"Runden\",\"Description\":\"Adds turbo\",\"Date\":\"01/01/2025\",\"Link\":\"https://example.com/Turbo.dll\",\"PictureLink\":\"\",\"FileName\":\"Turbo.dll\",\"Category\":\"Engine\",\"Changelog\":\"v1.2\",\"Dependency\":\"\"}]}";
    let mods = parse_modlist_json(raw).unwrap();
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "Turbo");
    assert_eq!(collect_categories(&mods), vec!["All", "Engine"]);

    let tmp = TempDir::new().unwrap();
    let prefix = tmp.path().join("TheLongDrive");
    let local_src = tmp.path().join("MyMod.dll");
    fs::write(&local_src, b"PE").unwrap();

    let mut cfg = AppConfig::default();
    let added = install_local_mod(&local_src, &prefix, &mut cfg).unwrap();
    assert_eq!(added, "MyMod.dll");

    cfg.installed_mods.insert(
        "Turbo.dll".to_string(),
        InstalledModRecord {
            file_name: "Turbo.dll".to_string(),
            name: "Turbo".to_string(),
            version: "1.0".to_string(),
            installed_at: String::new(),
            enabled: true,
        },
    );
    fs::write(prefix.join("Mods/Turbo.dll"), b"PE").unwrap();

    let scanned = scan_installed_mods(&prefix, &cfg, &mods);
    assert_eq!(scanned.len(), 2);
    let turbo = scanned.iter().find(|m| m.file_name == "Turbo.dll").unwrap();
    assert!(turbo.update_available);
    assert!(turbo.enabled);

    // Disable Turbo
    let disabled_path = set_mod_enabled(&turbo.actual_path, false, &mut cfg).unwrap();
    assert_eq!(
        disabled_path.file_name().unwrap().to_str().unwrap(),
        "Turbo.dll.disabled"
    );
    assert_eq!(canonical_dll_name("Turbo.dll.disabled").as_deref(), Some("Turbo.dll"));

    // Re-enable Turbo
    let enabled_path = set_mod_enabled(&disabled_path, true, &mut cfg).unwrap();
    assert_eq!(
        enabled_path.file_name().unwrap().to_str().unwrap(),
        "Turbo.dll"
    );

    // Remove Turbo
    remove_mod(&enabled_path, &mut cfg).unwrap();
    assert!(!enabled_path.exists());
    assert!(!cfg.installed_mods.contains_key("Turbo.dll"));
}

#[test]
fn test_beta_branch_detection_and_local_modpacks() {
    let acf_beta = r#"
"AppState"
{
    "appid" "1017180"
    "installdir" "The Long Drive"
    "UserConfig"
    {
        "BetaKey" "upcoming_beta"
    }
}
"#;
    assert_eq!(
        parse_appmanifest_beta_key(acf_beta).as_deref(),
        Some("upcoming_beta")
    );
    let mut disc = SteamDiscovery {
        branch: Some("public".to_string()),
        ..Default::default()
    };
    assert!(!disc.is_non_vanilla_branch());
    disc.branch = Some("upcoming_beta".to_string());
    assert!(disc.is_non_vanilla_branch());

    let txt = "\u{feff}BetterCrates.dll\r\n# comment\r\nRundenTurbo.dll\r\n";
    let parsed = parse_modpack_txt(txt);
    assert_eq!(parsed, vec!["BetterCrates.dll", "RundenTurbo.dll"]);

    let tmp = TempDir::new().unwrap();
    let prefix = tmp.path().join("TheLongDrive");
    save_local_modpack(&prefix, "MyPack", &parsed).unwrap();
    let packs = list_local_modpacks(&prefix);
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].name, "MyPack");
    assert_eq!(packs[0].mods, parsed);

    delete_local_modpack(&prefix, &packs[0].file_name).unwrap();
    assert!(list_local_modpacks(&prefix).is_empty());

    assert_eq!(
        rewrite_to_pages_mirror(
            "https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Modpacks/vanillaen.txt?inline=false"
        )
        .as_deref(),
        Some("https://kolbenlp.gitlab.io/WorkshopTLDMods/Modpacks/vanillaen.txt")
    );
    assert_eq!(rewrite_to_pages_mirror("https://example.com/a.dll"), None);
}

#[test]
fn test_broken_archive_detection_and_reload_cleanup() {
    let tmp = TempDir::new().unwrap();
    let prefix = tmp.path().join("TheLongDrive");
    let mods = prefix.join("Mods");
    fs::create_dir_all(&mods).unwrap();

    // A `.dll` file that actually contains a ZIP archive (legacy install bug).
    let mut zip_buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_buf));
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("M-ultiTool.dll", opts).unwrap();
        zw.write_all(b"PE").unwrap();
        zw.finish().unwrap();
    }
    fs::write(mods.join("M-ultiTool.dll"), &zip_buf).unwrap();
    fs::write(mods.join("Normal.dll"), b"MZ").unwrap();

    assert!(is_zip_archive(&zip_buf));
    assert!(file_is_zip_archive(&mods.join("M-ultiTool.dll")));
    assert!(!file_is_zip_archive(&mods.join("Normal.dll")));
    assert!(link_points_to_zip("https://example.com/mod.zip?inline=false"));
    assert!(!link_points_to_zip("https://example.com/mod.dll"));

    let broken = list_broken_mods(&prefix);
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0].0, "M-ultiTool.dll");

    // scan_installed_mods flags the archive-as-dll file.
    let scanned = scan_installed_mods(&prefix, &AppConfig::default(), &[]);
    let multi = scanned
        .iter()
        .find(|m| m.file_name == "M-ultiTool.dll")
        .unwrap();
    assert!(multi.broken_archive);
    let normal = scanned.iter().find(|m| m.file_name == "Normal.dll").unwrap();
    assert!(!normal.broken_archive);

    let mut cfg = AppConfig::default();
    cfg.installed_mods.insert(
        "M-ultiTool.dll".to_string(),
        InstalledModRecord {
            file_name: "M-ultiTool.dll".to_string(),
            name: "M-ultiTool".to_string(),
            version: "4.0.1".to_string(),
            installed_at: String::new(),
            enabled: true,
        },
    );
    cfg.installed_mods.insert(
        "Ghost.dll".to_string(),
        InstalledModRecord {
            file_name: "Ghost.dll".to_string(),
            name: "Ghost".to_string(),
            version: "1.0".to_string(),
            installed_at: String::new(),
            enabled: true,
        },
    );

    let client = tld_linux::core::workshop::build_http_client().unwrap();
    let report = reload_mods(&client, &prefix, &mut cfg, &[], |_, _, _| {});

    // Broken archive is detected, but without a catalog entry it cannot be repaired.
    assert_eq!(report.broken_found, 1);
    assert_eq!(report.repaired.len(), 0);
    assert_eq!(report.failed.len(), 1);
    assert!(report.failed[0].contains("not found"));
    // The card is moved aside so TLDLoader does not choke on a zip-as-dll file.
    assert_eq!(report.quarantined, vec!["M-ultiTool.dll".to_string()]);
    assert!(!mods.join("M-ultiTool.dll").exists());
    assert!(mods.join("M-ultiTool.dll.broken").exists());
    // Stale record for a file that no longer exists is pruned.
    assert_eq!(report.stale_records_removed, 1);
    assert!(!cfg.installed_mods.contains_key("Ghost.dll"));
    assert!(cfg.installed_mods.contains_key("M-ultiTool.dll"));

    // The quarantined file is no longer reported as an installed mod.
    let after = scan_installed_mods(&prefix, &cfg, &[]);
    assert!(after.iter().all(|m| m.file_name != "M-ultiTool.dll"));
    assert!(after.iter().any(|m| m.file_name == "Normal.dll"));
}

#[test]
fn test_security_guards_and_atomic_config() {
    let tmp = TempDir::new().unwrap();
    let prefix = tmp.path().join("TheLongDrive");
    let victim = tmp.path().join("victim.txt");
    fs::write(&victim, b"keep").unwrap();

    // Path traversal in delete_local_modpack must be rejected
    assert!(delete_local_modpack(&prefix, "../victim.txt").is_err());
    assert!(delete_local_modpack(&prefix, "../../victim.txt").is_err());
    assert!(victim.exists());

    // Local mod install cleans up existing .disabled duplicate
    let mods_dir = prefix.join("Mods");
    fs::create_dir_all(&mods_dir).unwrap();
    fs::write(mods_dir.join("Clean.dll.disabled"), b"old").unwrap();
    let src = tmp.path().join("Clean.dll");
    fs::write(&src, b"new").unwrap();
    let mut cfg = AppConfig::default();
    install_local_mod(&src, &prefix, &mut cfg).unwrap();
    assert!(mods_dir.join("Clean.dll").exists());
    assert!(!mods_dir.join("Clean.dll.disabled").exists());

    // Atomic config save leaves no .tmp file behind
    let cfg_path = tmp.path().join("config.json");
    cfg.save_to(&cfg_path).unwrap();
    assert!(cfg_path.exists());
    assert!(!cfg_path.with_extension("json.tmp").exists());
    let loaded = AppConfig::load_from(&cfg_path).unwrap();
    assert!(loaded.installed_mods.contains_key("Clean.dll"));
}

#[test]
fn test_check_mod_updates_flag_and_zip_disabled_cleanup() {
    let tmp = TempDir::new().unwrap();
    let prefix = tmp.path().join("TheLongDrive");
    let mods_dir = prefix.join("Mods");
    fs::create_dir_all(&mods_dir).unwrap();

    // Prepare a stale .disabled file and install a .zip containing the same .dll
    fs::write(mods_dir.join("Zipped.dll.disabled"), b"old").unwrap();
    let zip_path = tmp.path().join("Zipped.zip");
    {
        let f = fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("Zipped.dll", opts).unwrap();
        zw.write_all(b"new").unwrap();
        zw.finish().unwrap();
    }

    let mut cfg = AppConfig::default();
    install_local_mod(&zip_path, &prefix, &mut cfg).unwrap();
    assert!(mods_dir.join("Zipped.dll").exists());
    assert!(!mods_dir.join("Zipped.dll.disabled").exists());

    // Simulate outdated version in config vs catalog
    cfg.installed_mods.get_mut("Zipped.dll").unwrap().version = "1.0".to_string();
    let catalog = parse_modlist_json(
        r#"{"Mods":[{"Name":"Zipped","Version":"2.0","FileName":"Zipped.dll"}]}"#,
    )
    .unwrap();

    cfg.check_mod_updates = true;
    let enabled_scan = scan_installed_mods(&prefix, &cfg, &catalog);
    assert!(enabled_scan[0].update_available);

    cfg.check_mod_updates = false;
    let disabled_scan = scan_installed_mods(&prefix, &cfg, &catalog);
    assert!(!disabled_scan[0].update_available);
}
