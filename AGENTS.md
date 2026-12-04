# AGENTS.md — TLD-Linux Architecture & Maintenance Guide

Technical architecture memo and maintenance guide for **TLD-Linux**, a native Linux GTK4/Libadwaita mod loader and workshop manager for *The Long Drive* (AppID `1017180`) built around **TLDLoader** and **UnityDoorstop**.

---

## Version Changelog

- **v1.0.2 (Latest)**:
  - **Archive-Backed Mod Fix:** Mods whose catalog `FileName` is `.dll` but `Link` is a `.zip` (51 entries, including `M-ultiTool`) are now detected by ZIP magic/extension and extracted into `Mods/`; previously raw ZIP bytes were written as `.dll` and TLDLoader ignored them.
  - **Reload Mods Action:** Added **Settings → Mods → Reload Mods**, which repairs broken archive mods, prunes stale config records, and restarts the game (with confirmation) so TLDLoader rescans the `Mods` folder.
  - **Broken Mod Detection:** `scan_installed_mods` reports `broken_archive`, the Installed tab warns about such files, and the Workshop button becomes `Repair`.

- **v1.0.1**:
  - **Update Check & ZIP `.disabled` Fix:** Wired `config.check_mod_updates` into `scan_installed_mods` with instant UI refresh, and cleaned up stale `.dll.disabled` duplicates on `.zip` mod/modpack installs.
  - **UI Stability & Busy Guards:** Cached `Play / Launching... / Close Game` button state, protected active install/update/loader buttons from mid-operation `notify_ui` re-enabling, synced Workshop detail selection on filter/category change, validated empty modpack names, and removed the artificial delay in `Auto-Detect All`.
  - **HTTP & Packaging Polish:** Increased HTTP timeout to `120s`, synced `User-Agent` with `CARGO_PKG_VERSION`, fixed `tld-linux.metainfo.xml` license metadata (`MIT` / `CC0-1.0`), and added `256x256` PNG icon install to `PKGBUILD`.
  - **Architecture Docs & Tests:** Rewrote `AGENTS.md` for full codebase accuracy and added unit test coverage for `check_mod_updates` and `.zip` `.disabled` cleanup.

- **v1.0.0**:
  - **Native GTK4 / Libadwaita Interface:** Fixed `1160x640` non-resizable GNOME application (`io.github.qyzom.TldLinux`) with left navigation sidebar (`Workshop`, `Installed`, `Modpacks`, `Settings`), persistent `Play / Launching... / Close Game` launcher button, and `Ctrl+R` / `F5` full refresh shortcut.
  - **Automatic Steam & Proton Discovery:** Detects Native Steam, Flatpak Steam (`com.valvesoftware.Steam`), Snap Steam, secondary `libraryfolders.vdf` paths, Steam beta branches (`UserConfig.BetaKey`), `WINEDLLOVERRIDES` in `localconfig.vdf`, and `compatdata/1017180` Proton prefix.
  - **TLDLoader & Doorstop Integration:** One-click install, repair, game version check (`news.txt`), and uninstall of `TLDLoader.dll`, `0Harmony.dll`, `Mono.Cecil.dll`, `TLDLoaderBootstrap.dll`, `winhttp.dll`, `doorstop_config.ini`, and `TLDPatcher.zip` assets with IL2CPP branch guard.
  - **Workshop & Modpacks:** Searchable catalog with category filters, cached preview images (`PictureLink`), changelogs, recursive dependency resolution, curated Workshop modpacks, and local `.txt` modpack creation/editing/application (`My Modpacks`).
  - **Installed Mods Management:** Live search, enable/disable switches (`.dll` / `.dll.disabled`), mod info dialog, batch `Update All`, local `.dll`/`.zip` import, and configurable update checking (`check_mod_updates`).
  - **Security & Reliability:** `https://kolbenlp.gitlab.io/WorkshopTLDMods/` Pages mirror with fallback, `256 MiB` download & `512 MiB` ZIP extraction caps, ZipSlip traversal protection, path traversal checks in `delete_local_modpack`, and atomic `config.json` persistence.

---

## 1. Repository Layout

```text
TLD-Linux/
├── .github/workflows/release.yml   # CI (clippy + test) & x86_64/aarch64 AppImage, DEB, RPM, tarball releases
├── Cargo.toml                      # Dependencies, release profile, cargo-generate-rpm metadata
├── CHANGELOG.md                    # User-facing release changelog
├── AGENTS.md                       # This file (also parsed by release.yml for release notes)
├── README.md                       # Project overview, screenshots, Proton setup, install instructions
├── assets/
│   ├── logo.png                    # 256x256 application icon (embedded for runtime icon registration)
│   ├── icons/tld-linux.svg         # Scalable Adwaita application icon (embedded)
│   └── loader/                     # Embedded UnityDoorstop bootstrapper assets
│       ├── TLDLoaderBootstrap.dll
│       ├── doorstop_config.ini
│       └── winhttp.dll
├── images/                         # README screenshots (generated via TLD_SCREENSHOT_DIR)
│   ├── workshop.png
│   ├── installed.png
│   ├── modpacks.png
│   └── settings.png
├── packaging/
│   ├── arch/PKGBUILD               # Arch Linux / CachyOS package definition
│   ├── deb/build_deb.sh            # Debian package builder (amd64 / arm64)
│   └── linux/
│       ├── build_appimage.sh       # AppDir builder (x86_64 / aarch64)
│       ├── tld-linux.desktop       # Freedesktop desktop entry (io.github.qyzom.TldLinux)
│       └── tld-linux.metainfo.xml  # AppStream metadata
├── src/
│   ├── lib.rs                      # Exposes `core` and `ui` modules
│   ├── main.rs                     # AdwApplication entrypoint (`io.github.qyzom.TldLinux`)
│   ├── core/
│   │   ├── mod.rs
│   │   ├── config.rs               # XDG config (`config.json` atomic save/load) & cache paths
│   │   ├── mods.rs                 # Mod scanning, install, toggle, update, removal, local & workshop modpacks
│   │   ├── patcher.rs              # TLDLoader install/repair/uninstall, HTTP download & ZipSlip/size guards
│   │   ├── steam.rs                # Native/Flatpak/Snap Steam, VDF/ACF parsing, Proton prefix, /proc game control
│   │   └── workshop.rs             # Workshop & Modpack JSON client + local JSON & image cache
│   └── ui/
│       ├── mod.rs                  # Shared AppState, refresh hooks, mpsc bg workers, SmoothProgress, preview helper
│       ├── window.rs               # Fixed 1160x640 AdwApplicationWindow, sidebar, Play state machine, screenshots
│       ├── workshop.rs             # Searchable mod catalog, category filter, preview & changelog, install/remove
│       ├── installed.rs            # Searchable installed mods, switches, info dialog, Update All, local import
│       ├── modpacks.rs             # Sub-tabs: Workshop Modpacks & My Modpacks (create/edit/apply/delete)
│       └── settings.rs             # TLDLoader lifecycle, Reload Mods, LaunchOptions copy, paths, prefs, diagnostics
└── tests/
    └── core_tests.rs               # Unit tests for VDF/ACF, patcher, ZipSlip, mod lifecycle, security guards
```

---

## 2. Core Architecture & Data Flow

### `AppConfig` & Persistence (`src/core/config.rs`)
- Uses `directories::ProjectDirs::from("io.github.qyzom", "Qyzom", "tld-linux")`:
  - Config: `~/.config/tld-linux/config.json`
  - Cache: `~/.cache/tld-linux/` (`modlist_3.json`, `modpacks_3.json`, `images/<fnv1a>.img`)
- `AppConfig::save_to` writes to `config.json.tmp` and atomically renames to `config.json` to prevent corruption on crash.
- Tracks `steam_path`, `game_path`, `prefix_user_path`, `check_mod_updates` (default `true`), `show_modpacks_tab` (default `true`), and `installed_mods: HashMap<String, InstalledModRecord>`.

### Steam, Proton & Process Control (`src/core/steam.rs`)
1. Candidate roots checked in order (canonicalized & deduplicated):
   - `$XDG_DATA_HOME/Steam`
   - `~/.local/share/Steam`
   - `~/.steam/steam` and `~/.steam/root`
   - `~/.var/app/com.valvesoftware.Steam/.local/share/Steam` (Flatpak)
   - `~/snap/steam/common/.local/share/Steam` (Snap)
2. Parses `steamapps/libraryfolders.vdf` via `keyvalues-parser` to discover all secondary Steam libraries.
3. Checks `steamapps/appmanifest_1017180.acf` (`installdir`, `UserConfig.BetaKey`) and verifies `TheLongDrive.exe` / `TheLongDrive_Data`. Falls back to `common/The Long Drive` if manifest is absent.
4. Resolves the Wine/Proton user documents path:
   `<library>/steamapps/compatdata/1017180/pfx/drive_c/users/steamuser/Documents/TheLongDrive`
5. Inspects `userdata/*/config/localconfig.vdf` (read-only) for `WINEDLLOVERRIDES` + `winhttp` in app `1017180` `LaunchOptions`.
6. Game launch & process detection:
   - `launch_game` uses `flatpak run com.valvesoftware.Steam steam://rungameid/1017180` for Flatpak Steam, or `xdg-open` / `steam` otherwise.
   - `find_tld_pids` / `is_tld_running` / `stop_tld_game` scan `/proc/*/cmdline` for `TheLongDrive.exe`.

### TLDLoader & Doorstop (`src/core/patcher.rs`)
- Rejects IL2CPP beta builds early if `TheLongDrive_Data/Managed` is missing and `GameAssembly.dll`/`.so` is present.
- Game root (`<game_path>/`):
  - `winhttp.dll` (embedded Doorstop proxy DLL)
  - `doorstop_config.ini` (points `target_assembly` to `TheLongDrive_Data/Managed/TLDLoaderBootstrap.dll`)
- Managed assemblies (`<game_path>/TheLongDrive_Data/Managed/`):
  - `TLDLoaderBootstrap.dll` (embedded)
  - `TLDLoader.dll`, `0Harmony.dll`, `Mono.Cecil.dll` (fetched from `WorkshopDatabase8.6` via Pages mirror with GitLab raw fallback)
- Prefix assets (`<prefix_user_path>/Mods/Assets/`):
  - Extracted from `TLDPatcher.zip` via `safe_extract_zip`.
- Metadata & version tracking:
  - Game version is parsed from `<game_path>/TheLongDrive_Data/news.txt` (first line starting with `v` containing `:`).
  - Written to `<prefix_user_path>/Mods/patcher.tldlinux.json` (`PatcherMeta`) via `patcher.tldlinux.json.tmp` + rename, so a crashed install cannot corrupt the record.
  - The `Mods/Assets` folder is cleared before extracting `TLDPatcher.zip` so stale files from older loader versions are removed.
  - `check_loader_status` returns `NotInstalled`, `NeedsRepair { missing }`, `GameVersionChanged { installed_for, current }` (versions compared after trimming whitespace), or `Installed { game_version }`.

### Mods & Modpacks (`src/core/mods.rs`)
- Mods live in `<prefix_user_path>/Mods/` as `*.dll` (enabled) or `*.dll.disabled` (disabled).
- **Archive detection:** `is_zip_archive` / `file_is_zip_archive` / `link_points_to_zip` decide by ZIP magic (`PK\x03\x04`, `PK\x05\x06`, `PK\x07\x08`), `.zip` filename, or `.zip` link. Never trust `FileName` alone: 51 catalog mods (e.g. `M-ultiTool.dll` + `M-ultiTool_v3.0.2.zip`) are zip-backed.
- `scan_installed_mods` matches `.dll`/`.dll.disabled` files against `AppConfig.installed_mods` and the Workshop catalog. Respects `config.check_mod_updates` and sets `broken_archive` when a `.dll` file actually contains a ZIP.
- `install_workshop_mod_with_progress` resolves `Dependency` fields recursively with cycle detection (`visited` set), extracts zip-backed mods into `Mods/`, supports both `.dll` and `.zip` mods, and removes stale `.dll.disabled` counterparts.
- `reload_mods` powers **Settings → Reload Mods**: prunes config records whose files are gone, finds broken archives via `list_broken_mods`, re-downloads/reinstalls them from the catalog, and reports `ReloadReport { repaired, failed, quarantined, broken_found, stale_records_removed }`. Repaired mods that were `.dll.disabled` stay disabled; archives with no catalog entry are renamed to `<name>.dll.broken` so they cannot break TLDLoader.
- Local modpacks live in `<prefix_user_path>/Modpacks/*.txt` (one `.dll` filename per line, `#` comments allowed).
- `apply_mod_list` disables currently enabled mods not in the modpack, enables/keeps listed mods, and downloads missing ones from the Workshop catalog.

### Upstream Endpoints & Mirror (`src/core/workshop.rs`, `src/core/patcher.rs`)
- Mod catalog: `https://kolbenlp.gitlab.io/WorkshopTLDMods/modlist_3.json`
- Modpack catalog: `https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Modpacks/modlist_3.json`
- Loader binaries: `https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/Workshop/{TLDPatcher.zip,TLDLoader.dll,0Harmony.dll,Mono.Cecil.dll}`
- `download_bytes_with_progress` rewrites `https://gitlab.com/KolbenLP/WorkshopTLDMods/-/raw/WorkshopDatabase8.6/*` URLs to `https://kolbenlp.gitlab.io/WorkshopTLDMods/*` first to avoid GitLab raw `HTTP 429` rate limits, falling back to the original URL on error.

---

## 3. Security & Reliability Guards

1. **URL Scheme & Download Size Cap (`src/core/patcher.rs`):** Only `http://` and `https://` are allowed; downloads are capped at `MAX_DOWNLOAD_BYTES` (`256 MiB`).
2. **ZipSlip & ZIP Bomb Protection (`src/core/patcher.rs`):** `safe_extract_zip` enforces `enclosed_name()`, rejects `ParentDir`/`RootDir`/`Prefix` components, and caps total uncompressed bytes at `MAX_ZIP_UNCOMPRESSED_BYTES` (`512 MiB`).
3. **Path Traversal Guard (`src/core/mods.rs`):** `delete_local_modpack` rejects `/`, `\`, `.`, `..`, empty names, or any path where `file_name()` differs from the input.
4. **Atomic Config Writes (`src/core/config.rs`):** `AppConfig::save_to` writes `config.json.tmp` then atomically renames to `config.json`.
5. **Markup Escaping (`src/ui/*.rs`):** All untrusted strings (mod names, authors, paths, filenames, toast messages) passed to `adw::ActionRow` or `adw::Toast` must be escaped with `glib::markup_escape_text`.

---

## 4. UI & Build Rules

1. **Native GTK4 + Libadwaita Only:** No custom CSS hacks, no emoji characters; use only standard Adwaita widgets and symbolic icons (`*-symbolic`).
2. **Fixed Window Geometry:** `AdwApplicationWindow` is locked to `1160x640` (`WINDOW_WIDTH` x `WINDOW_HEIGHT`) with `resizable = false`.
3. **Non-Blocking Background Work:** All network requests, Steam discovery, and ZIP extractions run on background threads via `ui::spawn_bg` or `ui::spawn_bg_progress`, communicating with the GTK main loop over `std::sync::mpsc` + `glib::timeout_add_local`.
4. **State Synchronization:** Mutations to `AppState` call `st.refresh_local_state()` (or `st.redetect()`) followed by `AppState::notify_ui(&state)`. UI pages track their own busy flags (`installing_mod`, `is_updating`, `is_applying`, `is_loader_busy`) so `notify_ui` does not re-enable action buttons mid-operation.
5. **Runtime Icon & Desktop Registration (`src/ui/window.rs`):** `ensure_icon_registered()` installs the SVG/PNG icons into `~/.local/share/icons/hicolor/` and writes a user `.desktop` entry when `/usr/share/applications/io.github.qyzom.TldLinux.desktop` does not exist (skipped when `TLD_SCREENSHOT_DIR` is set).
6. **Automated Screenshots:** Running the binary with `TLD_SCREENSHOT_DIR=images` captures `workshop.png`, `installed.png`, `modpacks.png`, and `settings.png` and exits cleanly.
7. **Release Notes Coupling:** `.github/workflows/release.yml` extracts release highlights from `AGENTS.md` by matching `- **v<version>`. Keep the `## Version Changelog` format intact when bumping versions.
8. **Verification Gate:** Before any commit or release, run:
   ```bash
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```


---

## Documentation & Release Standards

### `README.md` Structure
All updates to `README.md` must preserve the unified section order:
1. Title, badges (`Version`, `License`, `Rust`, `UI`), and one-line summary
2. `## Overview`
3. `## Features`
4. `## Installation` (Prebuilt Releases + Building from Source)
5. `## Usage`
6. `## Project Structure`
7. `## License`

Every documented feature, packaging target, and file path must match the actual codebase.

### Version Sync Checklist
When bumping version `X.Y.Z`, update all of the following atomically:
- `Cargo.toml` (`version = "X.Y.Z"`) and `Cargo.lock`
- `packaging/arch/PKGBUILD` (`pkgver=X.Y.Z`)
- `packaging/deb/build_deb.sh` (`VERSION="${1:-X.Y.Z}"`)
- `packaging/linux/build_appimage.sh` (`VERSION="${1:-X.Y.Z}"`)
- `README.md` (Version badge)
- `CHANGELOG.md` (`## [X.Y.Z]`)

### Release Format & Workflow
- **Tag:** `vX.Y.Z`
- **Release Title:** `TLD-Linux vX.Y.Z`
- **Release Notes Source:** `.github/workflows/release.yml` extracts `## [X.Y.Z]` from `CHANGELOG.md`.
- **Verification before release:** `cargo clippy --all-targets -- -D warnings && cargo test`.
