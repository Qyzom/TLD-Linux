# AGENTS.md — TLD-Linux Architecture & Maintenance Guide

Technical architecture memo and maintenance guide for **TLD-Linux**, a native Linux GTK4/Libadwaita mod loader and workshop manager for *The Long Drive* (AppID `1017180`) built around **TLDLoader** and **UnityDoorstop**.

---

## Version Changelog

- **v0.1.0 (Latest)**:
  - **Native GTK4 / Libadwaita Interface:** Fixed `960x640` non-resizable GNOME application with left navigation sidebar (`Overview`, `Workshop`, `Installed`, `Modpacks`, `Settings`).
  - **Automatic Steam & Proton Discovery:** Detects Native Steam, Flatpak Steam (`com.valvesoftware.Steam`), Snap Steam, secondary `libraryfolders.vdf` paths, and `compatdata/1017180` Proton prefix.
  - **TLDLoader & Doorstop Integration:** One-click install, repair, game version check (`news.txt`), and uninstall of `TLDLoader.dll`, `0Harmony.dll`, `Mono.Cecil.dll`, `TLDLoaderBootstrap.dll`, `winhttp.dll`, `doorstop_config.ini`, and `TLDPatcher.zip` assets with ZipSlip protection.
  - **Workshop & Modpacks:** Searchable catalog with category filters, preview images (`PictureLink`), changelogs, dependency resolution, and curated modpack installation.
  - **Installed Mods Management:** Enable/disable switches (`.dll` / `.dll.disabled`), batch updates, local `.dll`/`.zip` import, and `WINEDLLOVERRIDES` launch option helper.

---

## 1. Repository Layout

```text
TLD-Linux/
├── .github/workflows/release.yml   # CI + x86_64 / aarch64 AppImage, DEB, RPM builds
├── Cargo.toml                      # Dependencies, release profile, cargo-generate-rpm metadata
├── assets/
│   ├── icons/tld-linux.svg         # Scalable Adwaita application icon
│   └── loader/                     # Embedded Doorstop bootstrapper assets
│       ├── TLDLoaderBootstrap.dll
│       ├── doorstop_config.ini
│       └── winhttp.dll
├── packaging/
│   ├── arch/PKGBUILD               # Arch Linux / CachyOS package definition
│   ├── deb/build_deb.sh            # Debian package builder (amd64 / arm64)
│   └── linux/
│       ├── build_appimage.sh       # AppDir builder (x86_64 / aarch64)
│       └── tld-linux.desktop       # Freedesktop desktop entry
├── src/
│   ├── lib.rs
│   ├── main.rs                     # AdwApplication entrypoint
│   ├── core/
│   │   ├── config.rs               # XDG config & installed mod tracking
│   │   ├── mods.rs                 # Mod install, toggle, update, removal, modpacks
│   │   ├── patcher.rs              # TLDLoader install/repair/uninstall & ZipSlip guard
│   │   ├── steam.rs                # Native/Flatpak/Snap Steam & Proton prefix discovery
│   │   └── workshop.rs             # Workshop & Modpack JSON client + local cache
│   └── ui/
│       ├── mod.rs                  # Shared AppState + background worker bridge (mpsc + timeout)
│       ├── window.rs               # Fixed 960x640 non-resizable AdwApplicationWindow
│       ├── overview.rs             # Environment status, TLDLoader actions, Steam launch
│       ├── workshop.rs             # Searchable mod catalog + preview & changelog pane
│       ├── installed.rs            # Installed mod switches, updates, local .dll/.zip import
│       ├── modpacks.rs             # Curated modpack browser & installer
│       └── settings.rs             # Path overrides, preferences, diagnostics log
└── tests/
    └── core_tests.rs               # Unit tests for VDF/ACF, patcher, ZipSlip, mod lifecycle
```

---

## 2. Steam, Proton & TLDLoader Mechanics

### Steam & Prefix Discovery (`src/core/steam.rs`)
1. Candidate roots checked in order:
   - `$XDG_DATA_HOME/Steam`
   - `~/.local/share/Steam`
   - `~/.steam/steam` and `~/.steam/root`
   - `~/.var/app/com.valvesoftware.Steam/.local/share/Steam` (Flatpak)
   - `~/snap/steam/common/.local/share/Steam` (Snap)
2. Parses `steamapps/libraryfolders.vdf` via `keyvalues-parser` to discover all secondary Steam libraries.
3. Checks `steamapps/appmanifest_1017180.acf` (`installdir`) and verifies `TheLongDrive.exe` / `TheLongDrive_Data`.
4. Resolves the Wine/Proton user documents path:
   `<library>/steamapps/compatdata/1017180/pfx/drive_c/users/steamuser/Documents/TheLongDrive`
5. Inspects `userdata/*/config/localconfig.vdf` for `WINEDLLOVERRIDES` + `winhttp` in app `1017180` `LaunchOptions` (read-only; never mutates `localconfig.vdf` while Steam may be running).

### TLDLoader File Layout (`src/core/patcher.rs`)
- Game root (`<game_path>/`):
  - `winhttp.dll` (embedded Doorstop proxy DLL)
  - `doorstop_config.ini` (points `target_assembly` to `TheLongDrive_Data/Managed/TLDLoaderBootstrap.dll`)
- Managed assemblies (`<game_path>/TheLongDrive_Data/Managed/`):
  - `TLDLoaderBootstrap.dll` (embedded)
  - `TLDLoader.dll` (fetched from `WorkshopDatabase8.6`)
  - `0Harmony.dll` (fetched from `WorkshopDatabase8.6`)
  - `Mono.Cecil.dll` (fetched from `WorkshopDatabase8.6`)
- Prefix assets (`<prefix_user_path>/Mods/Assets/`):
  - Extracted from `TLDPatcher.zip` using `safe_extract_zip` (strict `enclosed_name` + traversal check).
- Game version is parsed from `<game_path>/TheLongDrive_Data/news.txt` (first line starting with `v` containing `:`).

### Upstream Workshop Endpoints (`src/core/workshop.rs`)
- Mod catalog: `https://kolbenlp.gitlab.io/WorkshopTLDMods/modlist_3.json`
- Modpack catalog: `https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Modpacks/modlist_3.json`
- Loader binaries: `https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/{TLDPatcher.zip,TLDLoader.dll,0Harmony.dll,Mono.Cecil.dll}`

---

## 3. UI & Build Rules

1. **Native GTK4 + Libadwaita Only:** No custom CSS hacks, no emoji characters, only standard Adwaita symbolic icons (`*-symbolic`).
2. **Fixed Window Geometry:** `AdwApplicationWindow` is locked to `960x640` with `resizable = false`.
3. **Background Work:** All network requests and ZIP extractions run on background threads via `ui::spawn_bg` and report back to the GTK main loop through `std::sync::mpsc` + `glib::timeout_add_local`.
4. **Verification Gate:** Before any release or commit, run:
   ```bash
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
