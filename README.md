<div align="center">

<img src="assets/logo.png" alt="TLD-Linux Logo" width="110" />

# TLD-Linux

**Native Linux mod loader & workshop manager for *The Long Drive*.**  
*Pure Rust • GTK4 + Libadwaita • Native & Flatpak Steam • Proton Ready • x86_64 & ARM64*

[![Version](https://img.shields.io/badge/Version-v1.0.2-0ea5e9.svg)](https://github.com/Qyzom/TLD-Linux/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-GTK4_%2B_Libadwaita-blueviolet.svg)](https://gnome.pages.gitlab.gnome.org/libadwaita/)
[![Platform](https://img.shields.io/badge/Platform-x86__64%20%7C%20ARM64-brightgreen.svg)]()

<br/>

<img src="images/workshop.png" alt="TLD-Linux Workshop" width="760"/>

<br/><br/>

<img src="images/installed.png" alt="Installed Mods" width="375"/>
<img src="images/modpacks.png" alt="Modpacks Manager" width="375"/>

<br/><br/>

<img src="images/settings.png" alt="Loader & Settings" width="760"/>

</div>

---

### Overview

**TLD-Linux** is a fast, native Linux replacement for `TLDWorkshop.exe` built in pure Rust with **GTK4** and **Libadwaita**. It eliminates Wine/Java wrappers for mod management while integrating cleanly with **TLDLoader** and **UnityDoorstop** inside your Steam Proton prefix.

---

### Key Features

- **Automatic Steam & Proton Detection:** Discovers Native Steam, Flatpak Steam (`com.valvesoftware.Steam`), Snap Steam, and secondary `libraryfolders.vdf` libraries, resolving both the game directory and `compatdata/1017180` Proton prefix.
- **Full TLDLoader Lifecycle:** One-click install, repair, game-update detection (`news.txt`), and clean uninstall of `TLDLoader.dll`, `0Harmony.dll`, `Mono.Cecil.dll`, `TLDLoaderBootstrap.dll`, `winhttp.dll`, `doorstop_config.ini`, and `TLDPatcher.zip` assets.
- **Proton Launch Options Helper:** Checks `localconfig.vdf` and provides one-click clipboard copy for `WINEDLLOVERRIDES="winhttp=n,b" %command%`.
- **Workshop Catalog:** Search, filter by category, view mod previews, descriptions, changelogs, and install with automatic dependency resolution.
- **Installed Mods & Modpacks:** Toggle mods on/off (`.dll` / `.dll.disabled`), batch update, import local `.dll` or `.zip` mods, and install curated modpacks.
- **Reload & Repair:** Archive-backed mods (a `.dll` catalog entry whose download is a `.zip`, e.g. *M-ultiTool*) are now extracted correctly, and **Settings → Mods → Reload Mods** repairs existing broken installs before restarting the game so TLDLoader rescans the Mods folder.
- **Security & Reliability:** Strict ZipSlip path-traversal protection during archive extraction and non-blocking background I/O.

---

### Proton Setup

Because *The Long Drive* runs via Wine/Proton and **TLDLoader** uses `winhttp.dll` (UnityDoorstop), add the following to **Steam -> The Long Drive -> Properties -> Launch Options**:

```text
WINEDLLOVERRIDES="winhttp=n,b" %command%
```

> [!NOTE]
> Launch *The Long Drive* at least once in Steam before installing mods so that the `compatdata/1017180` Proton prefix is created.

---

### Installation

Prebuilt packages for **`x86_64`** and **`aarch64`** are available on the [Releases](https://github.com/Qyzom/TLD-Linux/releases) page:

- **AppImage (Portable):**
  ```bash
  chmod +x TLD-Linux-1.0.2-x86_64.AppImage
  ./TLD-Linux-1.0.2-x86_64.AppImage
  ```
- **Debian / Ubuntu:**
  ```bash
  sudo apt install ./tld-linux_1.0.2_amd64.deb
  ```
- **Fedora / RHEL:**
  ```bash
  sudo dnf install ./TLD-Linux-1.0.2-1.x86_64.rpm
  ```
- **Arch Linux / CachyOS:**
  Use [PKGBUILD](packaging/arch/PKGBUILD) (`makepkg -si`).

---

### Building from Source

```bash
# Arch / CachyOS
sudo pacman -S gtk4 libadwaita pkgconf base-devel rust

# Ubuntu / Debian
sudo apt install libgtk-4-dev libadwaita-1-dev pkg-config build-essential

# Build & Test
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

---

### License

Licensed under **MIT** — see [LICENSE](LICENSE).
