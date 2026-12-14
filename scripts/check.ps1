# Runs the four checks of the project: the formatting, the compiler, the
# tests and the linter.
#
# The checks are the ones the README names and the ones CI runs, so a change
# that is green here is green on every machine.
#
# The script prepares the MSVC environment by itself when it is not there yet
# (the toolchain of the project is the MSVC one and the tests link binaries),
# then runs the four checks one after another. A failing check does not stop
# the script: every check runs, each one prints its own exit code, and the
# script ends with a non-zero exit code when any of them failed.
#
# Usage:
#   pwsh -NoProfile -File scripts\check.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\check.ps1
$ErrorActionPreference = "Stop"
# A native command that fails must not throw: the script wants the exit code
# of every check, not the first failure. (PowerShell 7.3 and newer have this
# switch; on older versions the variable is simply unused.)
$PSNativeCommandUseErrorActionPreference = $false

$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $Root

# The four checks, in the order the README lists them.
$Checks = @(
    @{ Name = "cargo fmt --check"; Command = @("fmt", "--check") },
    @{ Name = "cargo check --all-targets"; Command = @("check", "--all-targets") },
    @{ Name = "cargo test"; Command = @("test") },
    @{ Name = "cargo clippy --all-targets --all-features -- -D warnings"; Command = @("clippy", "--all-targets", "--all-features", "--", "-D", "warnings") }
)

function Say($what) {
    Write-Host "==> $what"
}

# The build tools of this machine: what the installer calls them, and the
# script that puts their environment in place. A machine of ARM64 needs the
# ARM64 pair; the x64 script is called vcvars64.bat and not vcvarsx64.bat.
$HostTools = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") {
    @{ Component = "Microsoft.VisualStudio.Component.VC.Tools.ARM64"; Script = "vcvarsarm64.bat" }
} else {
    @{ Component = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"; Script = "vcvars64.bat" }
}

# The path of that script, or nothing when the build tools are not installed.
function Find-Vcvars {
    # The Visual Studio Installer knows where the build tools are, and it
    # knows about every edition and every version.
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $install = & $vswhere -latest -products * -requires $HostTools.Component -property installationPath
        if ($install) {
            $vcvars = Join-Path $install.Trim() "VC\Auxiliary\Build\$($HostTools.Script)"
            if (Test-Path $vcvars) { return $vcvars }
        }
    }
    # Without the installer, look in the usual places: a version directory
    # with the editions under it.
    foreach ($root in @("C:\Program Files\Microsoft Visual Studio", "C:\Program Files (x86)\Microsoft Visual Studio")) {
        if (-not (Test-Path $root)) { continue }
        foreach ($version in Get-ChildItem -Path $root -Directory | Sort-Object Name -Descending) {
            foreach ($edition in Get-ChildItem -Path $version.FullName -Directory) {
                $vcvars = Join-Path $edition.FullName "VC\Auxiliary\Build\$($HostTools.Script)"
                if (Test-Path $vcvars) { return $vcvars }
            }
        }
    }
    return $null
}

# Puts the environment of the build tools into this process, so the linker
# is there for the tests.
function Import-MsvcEnvironment($vcvars) {
    $lines = & cmd.exe /v:on /c "call `"$vcvars`" >nul && set"
    foreach ($line in $lines) {
        # The lines look like NAME=value; the hidden ones (=C:=...) start with
        # an equals sign and are skipped.
        if ($line -match "^([^=]+)=(.*)$") {
            [Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
        }
    }
}

# The linker is what the tests need; when it is there the environment is
# ready already.
function Test-MsvcReady {
    if (Get-Command link.exe -ErrorAction SilentlyContinue) { return $true }
    if (Get-Command cl.exe -ErrorAction SilentlyContinue) { return $true }
    return $false
}

if (-not (Test-MsvcReady)) {
    $vcvars = Find-Vcvars
    if (-not $vcvars) {
        Write-Host "==> 没有找到 $($HostTools.Script)" -ForegroundColor Red
        Write-Host "    装「使用 C++ 的桌面开发」：https://learn.microsoft.com/visualstudio/install/visual-studio-installation" -ForegroundColor Red
        exit 1
    }
    Say "准备 MSVC 环境 ($vcvars)"
    Import-MsvcEnvironment $vcvars
    if (-not (Test-MsvcReady)) {
        Write-Host "==> $($HostTools.Script) 没有把链接器准备好" -ForegroundColor Red
        exit 1
    }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "==> 没有找到 cargo" -ForegroundColor Red
    Write-Host "    装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）" -ForegroundColor Red
    exit 1
}

Say "工具链：$(& rustup show active-toolchain 2>$null)"
Say "Rust：$(& rustc --version)"

$Failed = @()
foreach ($check in $Checks) {
    Say $check.Name
    & cargo @($check.Command)
    $code = $LASTEXITCODE
    Write-Host "    退出码 $code"
    if ($code -ne 0) { $Failed += $check.Name }
}

if ($Failed.Count -gt 0) {
    Write-Host "==> 有检查没过：$($Failed -join '、')" -ForegroundColor Red
    exit 1
}

Say "四道检查都过了" -ForegroundColor Green
exit 0
