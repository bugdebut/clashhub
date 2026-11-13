#!/usr/bin/env bash
# Builds the macOS application bundle.
#
# The bundle is what makes the application show its own icon and start without
# a terminal window: the icon comes from the `Info.plist` of the bundle, and
# `open` hands the application to LaunchServices instead of a shell.
#
# The script checks what it needs before it builds, and says what to install
# when something is missing.
#
# Usage:
#   scripts/build-macos-app.sh              # release build
#   scripts/build-macos-app.sh --debug      # debug build
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="release"
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE="debug"
fi

APP_NAME="Yanet-Clash"
BUNDLE_ID="com.yanet.clash"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
DIST="$ROOT/dist"
APP="$DIST/$APP_NAME.app"

# Says what is missing and how to get it, then stops.
missing() {
    echo "==> 缺少 $1" >&2
    echo "    $2" >&2
    exit 1
}

if [[ ! "$(uname -s)" == "Darwin" ]]; then
    missing "macOS" "这个脚本只能在 macOS 上运行；Windows 用 scripts/build-windows.ps1，Linux 用 scripts/build-linux.sh。"
fi

command -v cargo >/dev/null 2>&1 ||
    missing "cargo" "装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）"
command -v rustup >/dev/null 2>&1 ||
    missing "rustup" "装 Rust：https://rustup.rs"
xcode-select -p >/dev/null 2>&1 ||
    missing "Xcode 的命令行工具" "xcode-select --install"

echo "==> 编译 ($PROFILE)"
if [[ "$PROFILE" == "release" ]]; then
    cargo build --release
else
    cargo build
fi

echo "==> 生成 $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$PROFILE/$APP_NAME" "$APP/Contents/MacOS/$APP_NAME"
cp "src/icon/macos/CatHead.icns" "$APP/Contents/Resources/CatHead.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleVersion</key>
    <string>$VERSION</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleExecutable</key>
    <string>$APP_NAME</string>
    <key>CFBundleIconFile</key>
    <string>CatHead</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

# A bundle that is not signed is refused by Gatekeeper on other machines, so
# it is signed with an ad-hoc signature here. A real distribution needs a
# developer certificate.
echo "==> 临时签名"
if ! command -v codesign >/dev/null 2>&1; then
    echo "    没有 codesign（Xcode 的命令行工具没装全），跳过签名；程序仍可在本机运行。"
elif ! codesign --force --sign - --timestamp=none "$APP" >/dev/null 2>&1; then
    echo "    签名失败，程序仍可在本机运行。"
fi

echo "==> 完成"
echo "    $APP"
echo "    启动（不带终端窗口）： open \"$APP\""
