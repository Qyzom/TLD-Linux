# Changelog

All notable changes to **TLD-Linux** are documented in this file.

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
