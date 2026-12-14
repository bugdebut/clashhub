#!/usr/bin/env bash
# Builds the macOS application bundle and the disk image it is handed out in.
#
# The bundle is what makes the application show its own icon and start without
# a terminal window: the icon comes from the `Info.plist` of the bundle, and
# `open` hands the application to LaunchServices instead of a shell.
#
# The disk image is what is published: `dist/ClashHub-<版本>-macos-<架构>.dmg`,
# with the bundle next to a shortcut of `/Applications`.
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

APP_NAME="ClashHub"
BUNDLE_ID="com.clashhub.app"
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

# The disk image is what is handed out: opening it shows the application next
# to a shortcut of `/Applications`, so the program is installed by dragging it
# there. The image is made after the signature, because the signature covers
# the bundle and not the image.
echo "==> 打包 dmg"
command -v hdiutil >/dev/null 2>&1 ||
    missing "hdiutil" "它是 macOS 自带的命令；这个脚本要在 macOS 上跑"
ARCH="$(uname -m)"
DMG="$DIST/$APP_NAME-$VERSION-macos-$ARCH.dmg"
STAGE="$DIST/dmg-stage"
rm -f "$DMG"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"
# A volume of the same name that is still mounted holds the name the new
# image wants.
hdiutil detach "/Volumes/$APP_NAME" >/dev/null 2>&1 || true
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
rm -rf "$STAGE"

echo "==> 完成"
echo "    $DMG"
echo "    装到系统里：双击镜像，把 $APP_NAME 拖到 Applications 上。"
echo "    本机试跑（不带终端窗口）： open \"$APP\""
