# Builds the Windows program: the executable and a zip of it.
#
# The executable never opens a console window (the program is built with
# `windows_subsystem = "windows"`), and `build.rs` puts the CatHead icon into
# it, so the zip is all there is to hand out.
#
# The architecture is chosen with -Arch: x86_64 (the default) or arm64. The
# ARM64 build needs the standard library of that target (`rustup target add
# aarch64-pc-windows-msvc`); on an ARM64 machine it is already there.
#
# The script checks what it needs before it builds, and says what to install
# when something is missing.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Debug
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Arm64
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $Root

$Debug = $args -contains "-Debug"
$Profile = if ($Debug) { "debug" } else { "release" }
# The architecture of the program: x86_64 or arm64.
$Arch = if ($args -contains "-Arm64") { "arm64" } else { "x86_64" }
# The Rust target that builds it.
$Target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }

$AppName = "ClashHub"
$Dist = Join-Path $Root "dist"
# The stage of each architecture is its own, so the two do not mix.
$Stage = Join-Path $Dist "$AppName-windows-$Arch"
$Version = (Select-String -Path (Join-Path $Root "Cargo.toml") -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$Zip = Join-Path $Dist "$AppName-$Version-windows-$Arch.zip"

# Says what is missing and how to get it, then stops.
function Missing($what, $how) {
    Write-Host "==> 缺少 $what" -ForegroundColor Red
    Write-Host "    $how" -ForegroundColor Red
    exit 1
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Missing "cargo" "装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）"
}
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    Missing "rustup" "装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）"
}
# The standard library of the target has to be there. The script does not
# install it by itself; it says how.
$Installed = rustup target list --installed
if ($Installed -notcontains $Target) {
    Missing "Rust 目标 $Target" "装上它：rustup target add $Target （ARM64 的 Windows 上已经有了）"
}

Write-Host "==> 编译 ($Profile, $Target)"
if ($Debug) {
    cargo build --target $Target
} else {
    cargo build --release --target $Target
}

Write-Host "==> 收集文件"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
Copy-Item (Join-Path $Root "target\$Target\$Profile\$AppName.exe") (Join-Path $Stage "$AppName.exe")
# The icon is already in the executable; the file next to it is for the
# shortcuts of the user.
Copy-Item (Join-Path $Root "src\icon\windows\CatHead-color.ico") (Join-Path $Stage "CatHead-color.ico")

Write-Host "==> 打包"
if (Test-Path $Zip) { Remove-Item -Force $Zip }
Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Zip

Write-Host "==> 完成"
Write-Host "    $Zip"
Write-Host "    装到系统里：把 $AppName.exe 拷到一个文件夹，右键它选「属性」，把「兼容性」里的「注册该文件用于重新启动」勾上。"
