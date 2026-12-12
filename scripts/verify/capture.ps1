# Takes the picture of a window of the program, clicks in it and scrolls
# it, so the program can be looked at without a person in front of it.
#
# The coordinates of the click and of the scroll are the coordinates of the
# picture that was saved. The picture is half the size of the window (the
# program draws itself at twice the size of the screen pixels on a screen
# with a scale of 200%), so the script multiplies them before it moves the
# mouse.
#
# Usage:
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action list
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action shot -TargetPid 1234 -Out shot.png
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action maximize -TargetPid 1234
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action resize -TargetPid 1234 -Width 1600 -Height 900
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action click -TargetPid 1234 -X 100 -Y 200
#   pwsh -NoProfile -File scripts\verify\capture.ps1 -Action wheel -TargetPid 1234 -X 100 -Y 200 -Delta -300
param(
    [ValidateSet("list", "shot", "maximize", "resize", "click", "wheel")]
    [string]$Action = "list",
    # The process whose window is used.
    [int]$TargetPid = 0,
    # Where the picture goes.
    [string]$Out = "",
    # The place of the click or of the scroll, in the coordinates of the
    # picture that was saved.
    [int]$X = 0,
    [int]$Y = 0,
    # How far the wheel turns; a negative number scrolls down.
    [int]$Delta = -120,
    [int]$Width = 1600,
    [int]$Height = 900,
    # The size of the picture compared to the window.
    [double]$Scale = 0.5
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path))

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class VerifyWindow {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint dx, uint dy, int data, UIntPtr extraInfo);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int command);
    [DllImport("user32.dll")]
    public static extern bool MoveWindow(IntPtr hWnd, int x, int y, int width, int height, bool repaint);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    public static IntPtr[] WindowsOf(uint wanted) {
        var found = new System.Collections.Generic.List<IntPtr>();
        EnumWindows((hWnd, extra) => {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (wanted == 0 || pid == wanted) {
                found.Add(hWnd);
            }
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }

    public static string TitleOf(IntPtr hWnd) {
        var text = new StringBuilder(512);
        GetWindowText(hWnd, text, text.Capacity);
        return text.ToString();
    }
}
'@

# Every window of the machine, with the process it belongs to.
function Get-AllWindows {
    $windows = @()
    foreach ($handle in [VerifyWindow]::WindowsOf(0)) {
        if (-not [VerifyWindow]::IsWindowVisible($handle)) { continue }
        $rect = New-Object VerifyWindow+RECT
        [VerifyWindow]::GetWindowRect($handle, [ref]$rect) | Out-Null
        $width = $rect.Right - $rect.Left
        $height = $rect.Bottom - $rect.Top
        if ($width -le 0 -or $height -le 0) { continue }
        $processId = 0
        [VerifyWindow]::GetWindowThreadProcessId($handle, [ref]$processId) | Out-Null
        $windows += [pscustomobject]@{
            Handle = $handle
            ProcessId = $processId
            Title = [VerifyWindow]::TitleOf($handle)
            Left = $rect.Left
            Top = $rect.Top
            Width = $width
            Height = $height
        }
    }
    return $windows
}

# The window of the process: the biggest visible one, because the program has
# a floating window next to the main one.
function Get-TargetWindow {
    $windows = Get-AllWindows | Where-Object { $_.ProcessId -eq $TargetPid } |
        Sort-Object -Property @{ Expression = { $_.Width * $_.Height }; Descending = $true }
    if (-not $windows) { return $null }
    return $windows[0]
}

if ($Action -eq "list") {
    foreach ($window in (Get-AllWindows | Sort-Object ProcessId)) {
        Write-Host ("pid {0,6}  {1,5}x{2,-5} at {3},{4}  {5}" -f
            $window.ProcessId, $window.Width, $window.Height, $window.Left, $window.Top, $window.Title)
    }
    exit 0
}

$target = Get-TargetWindow
if (-not $target) {
    Write-Host "==> 进程 $TargetPid 没有可见的窗口" -ForegroundColor Red
    exit 1
}
Write-Host "==> 窗口：$($target.Title) ($($target.Width)x$($target.Height) at $($target.Left),$($target.Top))"

if ($Action -eq "maximize") {
    [VerifyWindow]::ShowWindow($target.Handle, 3) | Out-Null
    Write-Host "==> 放到最大"
    exit 0
}

if ($Action -eq "resize") {
    [VerifyWindow]::MoveWindow($target.Handle, $target.Left, $target.Top, $Width, $Height, $true) | Out-Null
    Write-Host "==> 改成 $Width x $Height"
    exit 0
}

if ($Action -eq "click" -or $Action -eq "wheel") {
    # The picture is smaller than the window, so the place in the picture is
    # multiplied before the mouse goes there.
    $screenX = $target.Left + [int]($X / $Scale)
    $screenY = $target.Top + [int]($Y / $Scale)
    [VerifyWindow]::SetForegroundWindow($target.Handle) | Out-Null
    Start-Sleep -Milliseconds 300
    [VerifyWindow]::SetCursorPos($screenX, $screenY) | Out-Null
    Start-Sleep -Milliseconds 150
    if ($Action -eq "click") {
        [VerifyWindow]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        [VerifyWindow]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Write-Host "==> 点了 $screenX,$screenY"
    } else {
        [VerifyWindow]::mouse_event(0x0800, 0, 0, $Delta, [UIntPtr]::Zero)
        Write-Host "==> 转了轮子 $Delta 在 $screenX,$screenY"
    }
    exit 0
}

# The picture.
if (-not $Out) {
    $stamp = Get-Date -Format "HHmmss"
    $Out = Join-Path $Root "target\shots\shot-$stamp.png"
}
$outDir = Split-Path -Parent $Out
if ($outDir -and -not (Test-Path $outDir)) { New-Item -ItemType Directory -Force -Path $outDir | Out-Null }

$bitmap = New-Object System.Drawing.Bitmap $target.Width, $target.Height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$hdc = $graphics.GetHdc()
# The flag 2 draws the window even when it is covered by another one.
[VerifyWindow]::PrintWindow($target.Handle, $hdc, 2) | Out-Null
$graphics.ReleaseHdc($hdc)
$graphics.Dispose()

$width = [int]($target.Width * $Scale)
$height = [int]($target.Height * $Scale)
$scaled = New-Object System.Drawing.Bitmap $width, $height
$painter = [System.Drawing.Graphics]::FromImage($scaled)
$painter.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$painter.DrawImage($bitmap, 0, 0, $width, $height)
$painter.Dispose()
$bitmap.Dispose()
$scaled.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$scaled.Dispose()

Write-Host "==> 存了 $Out ($width x $height)"
Write-Host "    点它的地方就用这张图上的坐标：pwsh -NoProfile -File scripts\verify\capture.ps1 -Action click -TargetPid $TargetPid -X 100 -Y 200"
