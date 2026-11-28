# TLD-Linux

Native Linux GTK4 / Libadwaita mod loader and workshop manager for **The Long Drive** (built for **TLDLoader** and **Steam Proton**).

<p align="center">
  <img src="images/overview.png" alt="TLD-Linux Overview" width="460" />
  <img src="images/workshop.png" alt="TLD-Linux Workshop" width="460" />
</p>
<p align="center">
  <img src="images/modpacks.png" alt="TLD-Linux Modpacks" width="460" />
  <img src="images/settings.png" alt="TLD-Linux Settings" width="460" />
</p>

---

## Features

- **Automatic Steam & Proton Detection:** Finds native Steam, Flatpak Steam (`com.valvesoftware.Steam`), Snap Steam, and secondary Steam library folders (`libraryfolders.vdf`), locating both the game directory and the Proton `compatdata/1017180` prefix.
- **TLDLoader Management:** One-click install, repair, game-update check, and uninstall of `TLDLoader.dll`, `0Harmony.dll`, `Mono.Cecil.dll`, `TLDLoaderBootstrap.dll`, `winhttp.dll`, `doorstop_config.ini`, and `TLDPatcher.zip` assets.
- **Proton Launch Options Helper:** Checks `localconfig.vdf` and provides one-click copy for `WINEDLLOVERRIDES="winhttp=n,b" %command%`.
- **Workshop Catalog:** Browse, search, filter by category, inspect descriptions/changelogs/previews, and install mods with automatic dependency resolution.
- **Installed Mods Control:** Enable or disable mods (`.dll` / `.dll.disabled`), batch update, import local `.dll` or `.zip` mods, and open the Proton `Mods` folder.
- **Modpacks:** Browse and install curated modpacks directly into the prefix.
- **Native GNOME Interface:** Built with `gtk4` and `libadwaita`, locked to a fixed `960x640` window.

---

## Proton Setup Requirement

Because *The Long Drive* runs under Wine/Proton and `TLDLoader` hooks into the game via `winhttp.dll` (UnityDoorstop), add the following to **Steam -> The Long Drive -> Properties -> Launch Options**:

```text
WINEDLLOVERRIDES="winhttp=n,b" %command%
```

Launch the game at least once in Steam before installing mods so that the `compatdata/1017180` Proton prefix is initialized.

---

## Installation

Prebuilt packages for **`x86_64`** and **`aarch64`** are available on the [Releases](https://github.com/Qyzom/TLD-Linux/releases) page:

- **AppImage:** `chmod +x TLD-Linux-*-x86_64.AppImage && ./TLD-Linux-*-x86_64.AppImage`
- **Debian / Ubuntu:** `sudo apt install ./tld-linux_*_amd64.deb`
- **Fedora / RHEL:** `sudo dnf install ./TLD-Linux-*-1.x86_64.rpm`
- **Arch Linux / CachyOS:** Use `packaging/arch/PKGBUILD` (`makepkg -si`).

---

## Building from Source

### Dependencies

- **Arch / CachyOS:** `sudo pacman -S gtk4 libadwaita pkgconf base-devel rust`
- **Ubuntu / Debian:** `sudo apt install libgtk-4-dev libadwaita-1-dev pkg-config build-essential`
- **Fedora:** `sudo dnf install gtk4-devel libadwaita-devel pkgconf-pkg-config gcc`

### Build & Test

```bash
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

---

## License

This project is licensed under the **GPL-3.0-only** license — see [LICENSE](LICENSE) for details.
