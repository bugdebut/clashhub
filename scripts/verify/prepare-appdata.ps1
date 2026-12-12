# Prepares an isolated copy of the application data directory, so the program
# can be started without touching the data of the developer.
#
# The copy:
#   - has the automatic starts turned off: the launch at the login, the silent
#     launch, the automatic update of the subscriptions, the automatic start
#     of the core and the floating window;
#   - points the controller at the fake core, so the program talks HTTP to it
#     instead of the local socket, which belongs to the program itself.
#
# The directory is copied only when it is not there yet. Running the script
# again patches the copy again, which is what one does after the program wrote
# its runtime configuration afresh.
#
# Usage:
#   pwsh -NoProfile -File scripts\verify\prepare-appdata.ps1
#   pwsh -NoProfile -File scripts\verify\prepare-appdata.ps1 -Controller 127.0.0.1:19090
#   pwsh -NoProfile -File scripts\verify\prepare-appdata.ps1 -Destination target\verify-appdata-1
param(
    # The data directory of the developer to copy.
    [string]$Source = "",
    # Where the copy goes. The program reads <Destination>\clashhub.
    [string]$Destination = "",
    # The address of the fake core.
    [string]$Controller = "127.0.0.1:19090"
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path))

if (-not $Source) { $Source = Join-Path $env:APPDATA "clashhub" }
if (-not (Test-Path $Source)) {
    Write-Host "==> 没有找到数据目录 $Source" -ForegroundColor Red
    exit 1
}
$Source = (Resolve-Path $Source).Path

if (-not $Destination) {
    $stamp = Get-Date -Format "HHmmss"
    $Destination = Join-Path $Root "target\verify-appdata-$stamp"
}
$Destination = [System.IO.Path]::GetFullPath($Destination)
# The program puts its own directory below %APPDATA%, so the copy has the
# same shape.
$dataDir = Join-Path $Destination "clashhub"

if (Test-Path $dataDir) {
    Write-Host "==> 副本已经在了，只再改一遍设置：$Destination"
} else {
    Write-Host "==> 复制 $Source 到 $Destination"
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    $files = Get-ChildItem -Path $Source -Recurse -File
    foreach ($file in $files) {
        $relative = $file.FullName.Substring($Source.Length).TrimStart([char]92, [char]47)
        $target = Join-Path $dataDir $relative
        $parent = Split-Path -Parent $target
        if (-not (Test-Path $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
        Copy-Item -Force -LiteralPath $file.FullName -Destination $target
    }
    Write-Host "    复制了 $($files.Count) 个文件"
}

# The encoding without the byte order mark: the program reads YAML, and a
# mark at the beginning of the file is not YAML.
$utf8 = New-Object System.Text.UTF8Encoding($false)

function Set-FileText($path, $text) {
    [System.IO.File]::WriteAllText($path, $text, $utf8)
}

# The settings of the program: the automatic starts are turned off.
$applicationPath = Join-Path $dataDir "application.yaml"
if (Test-Path $applicationPath) {
    $text = [System.IO.File]::ReadAllText($applicationPath)
    foreach ($key in @("auto-launch", "silent-launch", "subscription-auto-update", "core-auto-start", "floating-window")) {
        $pattern = "(?m)^([ \t]*" + [regex]::Escape($key) + "[ \t]*:[ \t]*).*$"
        $text = [regex]::Replace($text, $pattern, "`$1false")
    }
    Set-FileText $applicationPath $text
    Write-Host "==> 关掉了自动启动：$applicationPath"
} else {
    Write-Host "==> 没有 $applicationPath，跳过" -ForegroundColor Yellow
}

# The runtime configuration: the local socket of the program is removed, so
# the program talks to the address of the fake core instead.
$runtimePath = Join-Path $dataDir "runtime.yaml"
if (Test-Path $runtimePath) {
    $text = [System.IO.File]::ReadAllText($runtimePath)
    $text = [regex]::Replace($text, "(?m)^external-controller-(pipe|unix):.*(\r?\n)?", "")
    if ($text -match "(?m)^external-controller:") {
        $text = [regex]::Replace($text, "(?m)^external-controller:.*$", "external-controller: $Controller")
    } else {
        $text = $text.TrimEnd() + "`n`nexternal-controller: $Controller`n"
    }
    Set-FileText $runtimePath $text
    Write-Host "==> 控制器指向 $Controller：$runtimePath"
} else {
    Write-Host "==> 没有 $runtimePath，跳过（程序自己会写一份，那时控制器还是本地的）" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "==> 隔离副本：$Destination"
Write-Host "    数据目录：$dataDir"
Write-Host "    起程序："
Write-Host "        `$env:APPDATA = '$Destination'"
Write-Host "        Start-Process target\debug\ClashHub.exe"
Write-Host "    假内核：pwsh -NoProfile -File scripts\verify\fake-core.ps1 -Port $($Controller.Split(':')[-1])"
