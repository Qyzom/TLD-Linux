#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.3}"
ARCH="${2:-amd64}"

PKG_DIR="target/deb-pkg"
rm -rf "$PKG_DIR"
mkdir -p "$PKG_DIR/DEBIAN"
mkdir -p "$PKG_DIR/usr/bin"
mkdir -p "$PKG_DIR/usr/share/applications"
mkdir -p "$PKG_DIR/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$PKG_DIR/usr/share/icons/hicolor/256x256/apps"

cp target/release/tld-linux "$PKG_DIR/usr/bin/tld-linux"
chmod 755 "$PKG_DIR/usr/bin/tld-linux"

cp packaging/linux/tld-linux.desktop "$PKG_DIR/usr/share/applications/io.github.qyzom.TldLinux.desktop"
cp assets/icons/tld-linux.svg "$PKG_DIR/usr/share/icons/hicolor/scalable/apps/io.github.qyzom.TldLinux.svg"
cp assets/logo.png "$PKG_DIR/usr/share/icons/hicolor/256x256/apps/io.github.qyzom.TldLinux.png"

cat << EOF > "$PKG_DIR/DEBIAN/control"
Package: tld-linux
Version: ${VERSION}
Section: games
Priority: optional
Architecture: ${ARCH}
Depends: libgtk-4-1 (>= 4.12), libadwaita-1-0 (>= 1.5)
Maintainer: Qyzom <https://github.com/Qyzom/TLD-Linux>
Description: Native Linux GTK4/Libadwaita mod loader and workshop manager for The Long Drive
EOF

dpkg-deb --build --root-owner-group "$PKG_DIR" "tld-linux_${VERSION}_${ARCH}.deb"
