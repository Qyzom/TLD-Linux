<div align="center">

<img src="assets/logo.png" alt="TLD-Linux Logo" width="110" />

# TLD-Linux

[![Version](https://img.shields.io/badge/Version-v1.0.3-blue.svg)](https://github.com/Qyzom/TLD-Linux/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-GTK4_%2B_Libadwaita-blueviolet.svg)](https://gnome.pages.gitlab.gnome.org/libadwaita/)

Native Linux mod loader & workshop manager for *The Long Drive* built with **Rust**, **GTK4**, and **Libadwaita**.

<br/>

<img src="images/workshop.png" alt="TLD-Linux Workshop" width="760"/>

</div>

---

## Overview

**TLD-Linux** is a fast, native Linux replacement for `TLDWorkshop.exe` written in pure Rust with **GTK4** and **Libadwaita**. It integrates **TLDLoader** and **UnityDoorstop** into your Steam Proton prefix without Wine/Java mod-manager wrappers.

---

## Features

- **Automatic Steam & Proton Discovery:** Detects Native, Flatpak, and Snap Steam installations, `libraryfolders.vdf`, beta branches, and `compatdata/1017180`.
- **TLDLoader & Doorstop Integration:** Atomic staged installation, repair, game version check, and clean uninstall.
- **Workshop & Dependency Resolution:** Searchable mod catalog with categories, preview images, changelogs, and recursive dependency resolution.
- **Installed Mods & Modpacks:** Enable/disable switches (`.dll` / `.dll.disabled`), batch updates, local `.dll`/`.zip` import, curated Workshop modpacks, and custom local `.txt` modpacks.
- **Native Launcher:** Persistent `Play / Launching... / Close Game` control and one-click `WINEDLLOVERRIDES="winhttp=n,b" %command%` copy.

---

## Installation

### Prebuilt Releases

Download AppImage, `.deb`, `.rpm`, or `.tar.gz` for `x86_64` and `aarch64` from [**Releases**](https://github.com/Qyzom/TLD-Linux/releases/latest).

### Building from Source

```bash
cargo build --release
./target/release/tld-linux
```

Requires Rust, GTK4 (`libgtk-4-dev`), and Libadwaita (`libadwaita-1-dev`).

---

## Usage

1. Launch **TLD-Linux** and verify Steam / Proton paths in **Settings**.
2. Click **Install TLDLoader** and add `WINEDLLOVERRIDES="winhttp=n,b" %command%` to *The Long Drive* launch options in Steam.
3. Browse **Workshop** or **Modpacks** to install mods, and manage them in **Installed**.

---

## Project Structure

```text
TLD-Linux/
├── .github/workflows/release.yml      # CI (clippy + test) & multi-arch releases
├── assets/                            # Icons, desktop entry, embedded loader assets
├── images/                            # README screenshots
├── packaging/                         # Arch PKGBUILD, DEB, RPM, AppImage scripts
├── src/
│   ├── core/                          # Config, mods, modpacks, patcher, steam, workshop
│   ├── ui/                            # GTK4/Adwaita views & window state
│   ├── lib.rs
│   └── main.rs
├── tests/core_tests.rs
├── CHANGELOG.md
├── AGENTS.md
├── README.md
└── LICENSE
```

---

## License

MIT License — see [LICENSE](LICENSE) for details.
