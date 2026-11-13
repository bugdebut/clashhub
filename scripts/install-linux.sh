#!/usr/bin/env bash
# Installs the program that `scripts/build-linux.sh` built.
#
# The files go to the usual places: the program to /usr/local/bin, the icon to
# the icon theme and the menu entry to the applications menu. Everything needs
# to be written as the root, so the script asks for it when it is not.
#
# Usage:
#   scripts/build-linux.sh      # build
#   sudo scripts/install-linux.sh   # install
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

APP_NAME="Yanet-Clash"
DESKTOP_ID="yanet-clash"
DIST="$ROOT/dist"
STAGE="$DIST/$DESKTOP_ID"

missing() {
    echo "==> 缺少 $1" >&2
    echo "    $2" >&2
    exit 1
}

if [[ ! -d "$STAGE" ]]; then
    missing "打包好的文件" "先跑 scripts/build-linux.sh"
fi

if [[ "$(id -u)" != "0" ]]; then
    echo "==> 要写 /usr/local/bin 和 /usr/share，用 root 再跑一次：" >&2
    echo "    sudo $0" >&2
    exit 1
fi

echo "==> 装程序"
install -Dm755 "$STAGE/bin/$APP_NAME" "/usr/local/bin/$APP_NAME"

echo "==> 装图标"
install -Dm644 "$STAGE/share/icons/hicolor/256x256/apps/$DESKTOP_ID.png" \
    "/usr/share/icons/hicolor/256x256/apps/$DESKTOP_ID.png"

echo "==> 装菜单入口"
install -Dm644 "$STAGE/share/applications/$DESKTOP_ID.desktop" \
    "/usr/share/applications/$DESKTOP_ID.desktop"

echo "==> 完成"
echo "    程序： /usr/local/bin/$APP_NAME"
echo "    菜单： $DESKTOP_ID"
