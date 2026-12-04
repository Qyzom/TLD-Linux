#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.3}"
ARCH="${2:-x86_64}"
BUILD_DATE="$(date -u +%Y-%m-%d)"

APPDIR="target/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/applications"
mkdir -p "$APPDIR/usr/share/metainfo"
mkdir -p "$APPDIR/usr/share/appdata"
mkdir -p "$APPDIR/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/256x256/apps"

cp target/release/tld-linux "$APPDIR/usr/bin/tld-linux"
chmod 755 "$APPDIR/usr/bin/tld-linux"

cp packaging/linux/tld-linux.desktop "$APPDIR/usr/share/applications/io.github.qyzom.TldLinux.desktop"
echo "X-AppImage-Version=${VERSION}" >> "$APPDIR/usr/share/applications/io.github.qyzom.TldLinux.desktop"
cp "$APPDIR/usr/share/applications/io.github.qyzom.TldLinux.desktop" "$APPDIR/io.github.qyzom.TldLinux.desktop"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@DATE@/${BUILD_DATE}/g" packaging/linux/tld-linux.metainfo.xml > "$APPDIR/usr/share/metainfo/io.github.qyzom.TldLinux.metainfo.xml"
cp "$APPDIR/usr/share/metainfo/io.github.qyzom.TldLinux.metainfo.xml" "$APPDIR/usr/share/appdata/tld-linux.appdata.xml"
cp assets/icons/tld-linux.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/io.github.qyzom.TldLinux.svg"
cp assets/logo.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/io.github.qyzom.TldLinux.png"
cp assets/logo.png "$APPDIR/io.github.qyzom.TldLinux.png"
cp assets/logo.png "$APPDIR/.DirIcon"

cat << 'EOF' > "$APPDIR/AppRun"
#!/bin/sh
SELF=$(readlink -f "$0")
HERE=${SELF%/*}
export PATH="${HERE}/usr/bin:${PATH}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/tld-linux" "$@"
EOF
chmod 755 "$APPDIR/AppRun"

echo "Prepared AppDir for TLD-Linux ${VERSION} (${ARCH})"
