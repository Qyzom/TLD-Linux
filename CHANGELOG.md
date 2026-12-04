# Changelog

All notable changes to **TLD-Linux** are documented in this file.

## [1.0.3] - 2026-12-04

### Bug Fixes
- Stage `TLDLoader` downloads and `TLDPatcher.zip` extraction in a temporary directory before replacing `Mods/Assets` so network failures never leave `Mods/Assets` deleted.
- Save renamed local modpack before deleting the old modpack file to prevent data loss on write errors.
- Handle HTTP client creation errors gracefully in UI initialization instead of panicking.
- Surface missing catalog mods in logs and toasts when applying local modpacks.
- Migrate `Reload Mods` confirmation dialog from deprecated `adw::MessageDialog` to `adw::AlertDialog` with parent window binding.
- Check `kill` exit status in `stop_tld_game()` and fix `"New"` button wording in empty `My Modpacks` state.

### Documentation & Cleanup
- Remove unused `Modpack/` (singular) directory creation in `install_loader`.
- Update `.github/workflows/release.yml` to extract release notes from `CHANGELOG.md`.
- Standardize `README.md`, `AGENTS.md`, and packaging default version fallbacks (`1.0.3`).

## [1.0.2] - 2026-12-01

### Added
- **Reload Mods (Settings → Mods):** New `Reload Mods` action that repairs broken mod files, prunes stale config records, and restarts *The Long Drive* (after confirmation) so TLDLoader rescans the `Mods` folder.

### Fixed
- **Archive-Backed Mods Not Loading:** Catalog entries whose `FileName` ends in `.dll` but whose `Link` points to a `.zip` (51 mods, including `M-ultiTool`) were saved as raw ZIP bytes in `Mods/*.dll`, so TLDLoader ignored them. Install/update/modpack flows now detect archives by file magic and extension, extract them into `Mods/`, and register every contained `.dll`.
- **Broken Mod Visibility:** `scan_installed_mods` now flags `.dll` files that are actually archives (`broken_archive`), the `Installed` tab marks them, and the Workshop detail button switches to `Repair`.
- **Unrepairable Files Are Quarantined:** If a broken archive has no workshop catalog entry, `Reload Mods` renames it to `<name>.dll.broken` instead of leaving zip bytes where TLDLoader expects an assembly, so the remaining mods still load. Repaired mods that were disabled stay disabled.
- **Loader Reinstall Cleanliness:** Installing TLDLoader now clears `Mods/Assets` before extracting `TLDPatcher.zip`, writes `patcher.tldlinux.json` atomically, and compares game versions after trimming whitespace (avoids false "version changed" prompts).
- **Local Archive Import:** Importing a local file that is a ZIP regardless of its `.dll`/`.zip` extension now extracts it instead of copying it verbatim.

### Tests
- Added `test_broken_archive_detection_and_reload_cleanup` covering archive magic detection, broken-mod listing, stale record pruning, and `broken_archive` scanning.

## [1.0.1] - 2026-11-29

### Fixed
- **Update Check Preference:** Wired `config.check_mod_updates` into `scan_installed_mods` and made toggling `Check for Mod Updates` in Settings immediately refresh mod update badges and counts.
- **ZIP `.disabled` Cleanup:** Removed stale `<mod>.dll.disabled` files when installing or updating mods from `.zip` archives (Workshop, local import, and `.zip` modpacks).
- **Play Button State Stability:** Cached the `Play / Launching... / Close Game` visual state so the 1.2s process poll no longer recreates button child widgets unnecessarily.
- **UI Busy Guards & Filtering:** Prevented background `notify_ui` refreshes from re-enabling action buttons during active installs/updates/loader operations; synced Workshop detail selection when filtering or switching categories; validated empty modpack names and surfaced delete errors in `My Modpacks`; removed the artificial 450ms delay in `Auto-Detect All`.
- **HTTP Timeout & User-Agent:** Increased download request timeout to `120s` (with `15s` connect timeout) and synced the `User-Agent` header with `CARGO_PKG_VERSION`.
- **Packaging Metadata:** Fixed `tld-linux.metainfo.xml` license tags to `MIT` / `CC0-1.0` and added `256x256` PNG icon installation to `packaging/arch/PKGBUILD`.

### Documentation & Tests
- **AGENTS.md:** Updated architecture documentation to reflect the full v1.0.x codebase, data flows, security guards, and UI rules.
- **Tests:** Added `test_check_mod_updates_flag_and_zip_disabled_cleanup` in `tests/core_tests.rs`.

## [1.0.0] - 2026-11-29

### Added
- **Search in Installed Tab:** Live `SearchEntry` filtering installed mods by display name and `.dll` filename, with a dedicated `No Matching Mods` empty state.
- **Immediate Full Refresh:** Clicking the header refresh button (or pressing `Ctrl+R` / `F5`) immediately re-detects Steam/Proton paths, `TLDLoader` status, `WINEDLLOVERRIDES`, installed mods, and local modpacks before syncing the Workshop catalog.
- **Keyboard Shortcuts:** Added `Ctrl+R` and `F5` for full environment & catalog refresh.
- **Tooltips & Accessibility:** Added descriptive tooltips across toolbar actions and mod row controls.
- **Security & Stability Tests:** Added unit tests for path traversal rejection in `delete_local_modpack`, `.disabled` cleanup on local `.dll` install, atomic config writes, and Pages mirror URL rewriting.

### Fixed
- **GNOME / Wayland App Icon:** Set `gtk::Window::set_default_icon_name("io.github.qyzom.TldLinux")`, installed both SVG and `256x256` PNG icons into `hicolor`, and registered a user `.desktop` entry with `StartupWMClass` for AppImage/standalone runs.
- **GitLab Raw `HTTP 429` Rate Limits:** Routed `WorkshopDatabase8.6` mod, modpack, and preview image downloads through the official `https://kolbenlp.gitlab.io/WorkshopTLDMods/` mirror first with automatic fallback.
- **Installed Mod Info Dialog Layout:** Centered and aligned the `260x260` preview image and metadata group to match the Workshop detail view.
- **Mod Filename & Dependency Edge Cases:** Stripped URL query parameters (`?inline=false`) when deriving fallback filenames, fixed dependency deduplication keys when `file_name` is empty, and removed stale `.dll.disabled` duplicates when importing a local `.dll`.
- **Toast Queue & Progress Bar Isolation:** Dismissed active toasts before showing new ones during bulk operations, and scoped progress bars strictly to the actively installing mod or modpack.
- **Settings Vertical Spacing:** Tightened margins and spacing so preferences fit cleanly inside the fixed `1160x640` window.

### Security
- **Path Traversal Prevention:** Validated filenames in `delete_local_modpack` to block `/`, `\`, `.`, and `..` traversal outside the `Modpacks/` directory.
- **Download & ZIP Bomb Limits:** Enforced `http://`/`https://` URL schemes, capped remote downloads at `256 MiB`, bounded initial buffer allocation, and capped uncompressed ZIP extraction at `512 MiB` alongside existing ZipSlip protection.
- **Atomic Config Persistence:** Updated `AppConfig::save_to` to write a temporary file and atomically rename it to prevent `config.json` corruption on crash.
