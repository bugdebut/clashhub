#!/usr/bin/env bash
# Builds the Linux program: the executable, the files a desktop menu needs and
# a tarball of them.
#
# The script checks what it needs before it builds, and says what to install
# when something is missing.
#
# Usage:
#   scripts/build-linux.sh              # release build
#   scripts/build-linux.sh --debug      # debug build
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="release"
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE="debug"
fi

APP_NAME="Yanet-Clash"
DESKTOP_ID="yanet-clash"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
DIST="$ROOT/dist"
STAGE="$DIST/$DESKTOP_ID"
TARBALL="$DIST/$DESKTOP_ID-$VERSION-linux-x86_64.tar.gz"

# Says what is missing and how to get it, then stops.
missing() {
    echo "==> 缺少 $1" >&2
    echo "    $2" >&2
    exit 1
}

command -v cargo >/dev/null 2>&1 ||
    missing "cargo" "装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）"
command -v rustup >/dev/null 2>&1 ||
    missing "rustup" "装 Rust：https://rustup.rs"
command -v tar >/dev/null 2>&1 ||
    missing "tar" "装 tar（Debian/Ubuntu：apt install tar；Fedora：dnf install tar）"

echo "==> 编译 ($PROFILE)"
if [[ "$PROFILE" == "release" ]]; then
    cargo build --release
else
    cargo build
fi

echo "==> 收集文件"
rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/share/applications" "$STAGE/share/icons/hicolor/256x256/apps"
cp "target/$PROFILE/$APP_NAME" "$STAGE/bin/$APP_NAME"
cp "src/icon/web/cat-256.png" "$STAGE/share/icons/hicolor/256x256/apps/$DESKTOP_ID.png"

cat > "$STAGE/share/applications/$DESKTOP_ID.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$APP_NAME
Name[zh_CN]=$APP_NAME
Comment=A desktop client for mihomo
Comment[zh_CN]=mihomo 的桌面客户端
Exec=$APP_NAME
Icon=$DESKTOP_ID
Terminal=false
Categories=Network;
DESKTOP

echo "==> 打包"
tar -czf "$TARBALL" -C "$DIST" "$DESKTOP_ID"

echo "==> 完成"
echo "    $TARBALL"
echo "    装到系统里： sudo ./install-linux.sh（或者把 share/ 拷到 /usr/share，把 bin/ 里的程序拷到 /usr/local/bin）"
