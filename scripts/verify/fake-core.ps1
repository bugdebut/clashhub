# A fake mihomo core.
#
# It answers the HTTP requests of the program with the data of the real
# subscription database, so the program can be looked at without the real core
# running and without touching the core of the developer.
#
# The program talks to its own core over the local socket (a named pipe on
# Windows, a Unix socket on the other systems), and that socket belongs to the
# program. This fake core listens on TCP instead; prepare-appdata.ps1 points
# the runtime configuration of the isolated copy at this address.
#
# What it answers:
#   GET /proxies                 the groups and the nodes, as mihomo writes them
#   GET /providers/proxies       an empty list of providers
#   GET /version                 the version of the fake core
#   GET /configs                 the mode and TUN state of the fake core
#   PATCH /configs               changes the mode or the TUN state
#   PUT /configs?force=true      counts a reload of the configuration
#   GET /connections             no connections
#   GET /memory                  a small number of bytes
#   GET /traffic                 no traffic
#   GET /logs                    no log lines
#   GET /proxies/<name>/delay    the delay the fake core gives every node
#
# Usage:
#   pwsh -NoProfile -File scripts\verify\fake-core.ps1
#   pwsh -NoProfile -File scripts\verify\fake-core.ps1 -Port 19090 -Latency 120
#   pwsh -NoProfile -File scripts\verify\fake-core.ps1 -NoDatabase
param(
    # The subscription database the data comes from.
    [string]$Database = "",
    # The port the fake core listens on.
    [int]$Port = 19090,
    # The delay every node is given, in milliseconds.
    [int]$Latency = 120
)

$ErrorActionPreference = "Stop"

# sqlite3 reads the database. macOS has it; on Windows it comes with the
# platform tools of Android or with any other sqlite3 build.
function Find-Sqlite {
    $found = Get-Command sqlite3 -ErrorAction SilentlyContinue
    if ($found) { return $found.Source }
    $winget = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages"
    if (Test-Path $winget) {
        $exe = Get-ChildItem -Path $winget -Recurse -Filter sqlite3.exe -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($exe) { return $exe.FullName }
    }
    return $null
}

# The rows of one query. sqlite3 writes JSON in several lines, so the lines
# are joined before they are read as one document.
function Read-Rows($sqlite, $database, $sql) {
    $raw = & $sqlite -json $database $sql
    if (-not $raw) { return @() }
    $text = ($raw -join "`n")
    if (-not $text.Trim()) { return @() }
    return @($text | ConvertFrom-Json)
}

# The name the core knows a node by: the prefix of the subscription and the
# name of the node.
function Get-RuntimeName($row) {
    $prefix = ""
    if ($row.PSObject.Properties.Name -contains "prefix" -and $row.prefix) { $prefix = $row.prefix }
    return "$prefix$($row.name)"
}

# The type of a node as mihomo writes it.
function Get-CoreKind($kind) {
    switch ("$kind".ToLower()) {
        "vless" { return "Vless" }
        "ss" { return "Shadowsocks" }
        "shadowsocks" { return "Shadowsocks" }
        "trojan" { return "Trojan" }
        "vmess" { return "Vmess" }
        "hysteria" { return "Hysteria" }
        "hysteria2" { return "Hysteria2" }
        "tuic" { return "Tuic" }
        "snell" { return "Snell" }
        "http" { return "Http" }
        "socks5" { return "Socks5" }
        "wireguard" { return "WireGuard" }
        "anytls" { return "AnyTLS" }
        "direct" { return "Direct" }
        "reject" { return "Reject" }
        default {
            if (-not "$kind") { return "Selector" }
            return "$kind".Substring(0, 1).ToUpper() + "$kind".Substring(1)
        }
    }
}

# Reads the database and builds the map of proxies the core would report:
# the nodes, the exit groups and the policy groups, with the members they
# hold and the one they point at.
function Build-Proxies($sqlite, $database) {
    $proxies = [ordered]@{}

    $nodeNames = @{}
    $nodeKinds = @{}
    foreach ($row in (Read-Rows $sqlite $database "SELECT n.id AS id, n.name AS name, n.kind AS kind, s.name_prefix AS prefix FROM nodes n LEFT JOIN subscriptions s ON s.id = n.subscription_id")) {
        $nodeNames[$row.id] = Get-RuntimeName $row
        $nodeKinds[$row.id] = Get-CoreKind $row.kind
    }

    $exitNames = @{}
    foreach ($row in (Read-Rows $sqlite $database "SELECT id, name FROM node_groups")) {
        $exitNames[$row.id] = $row.name
    }

    $exitMembers = @{}
    foreach ($row in (Read-Rows $sqlite $database "SELECT group_id, node_id FROM node_group_members")) {
        if (-not $exitMembers.ContainsKey($row.group_id)) { $exitMembers[$row.group_id] = @() }
        $exitMembers[$row.group_id] += $row.node_id
    }

    $policyNames = @{}
    foreach ($row in (Read-Rows $sqlite $database "SELECT id, name FROM policy_groups")) {
        $policyNames[$row.id] = $row.name
    }

    $policyMembers = @{}
    foreach ($row in (Read-Rows $sqlite $database "SELECT group_id, position, source, reference FROM policy_group_members ORDER BY group_id, position")) {
        if (-not $policyMembers.ContainsKey($row.group_id)) { $policyMembers[$row.group_id] = @() }
        $policyMembers[$row.group_id] += $row
    }

    # The name a member of a policy group is known by: an exit group by its
    # own name, a node by the name the core gives it, and the built-in group
    # of the program by its own name.
    $memberName = {
        param($row)
        if ($row.source -eq "group") {
            if ($exitNames.ContainsKey($row.reference)) { return $exitNames[$row.reference] }
            if ($policyNames.ContainsKey($row.reference)) { return $policyNames[$row.reference] }
            return $row.reference
        }
        if ($nodeNames.ContainsKey($row.reference)) { return $nodeNames[$row.reference] }
        return $row.reference
    }

    # The nodes.
    foreach ($id in $nodeNames.Keys) {
        $proxies[$nodeNames[$id]] = [ordered]@{
            name = $nodeNames[$id]
            type = $nodeKinds[$id]
            udp = $true
            alive = $true
            history = @(@{ time = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ"); delay = $Latency })
        }
    }

    # The exit groups.
    foreach ($id in $exitNames.Keys) {
        $members = @()
        if ($exitMembers.ContainsKey($id)) {
            foreach ($nodeId in $exitMembers[$id]) {
                if ($nodeNames.ContainsKey($nodeId)) { $members += $nodeNames[$nodeId] }
            }
        }
        $now = ""
        if ($members.Count -gt 0) { $now = $members[0] }
        $proxies[$exitNames[$id]] = [ordered]@{
            name = $exitNames[$id]
            type = "Selector"
            now = $now
            all = $members
            history = @()
        }
    }

    # The policy groups.
    foreach ($id in $policyNames.Keys) {
        $members = @()
        if ($policyMembers.ContainsKey($id)) {
            foreach ($row in $policyMembers[$id]) { $members += (& $memberName $row) }
        }
        $now = ""
        if ($members.Count -gt 0) { $now = $members[0] }
        $proxies[$policyNames[$id]] = [ordered]@{
            name = $policyNames[$id]
            type = "Selector"
            now = $now
            all = $members
            history = @()
        }
    }

    return $proxies
}

# A small payload for when there is no database to read.
function Get-EmptyProxies {
    return [ordered]@{
        "DIRECT" = [ordered]@{ name = "DIRECT"; type = "Direct"; history = @() }
        "REJECT" = [ordered]@{ name = "REJECT"; type = "Reject"; history = @() }
    }
}

$database = $Database
if (-not $database) { $database = Join-Path $env:APPDATA "clashhub\subscriptions.sqlite3" }

$proxies = Get-EmptyProxies
if (Test-Path $database) {
    $sqlite = Find-Sqlite
    if (-not $sqlite) {
        Write-Host "==> 没有找到 sqlite3" -ForegroundColor Red
        Write-Host "    装一个 sqlite3（macOS 自带 ✓；Windows 上 winget install SQLite.SQLite）✓" -ForegroundColor Red
        exit 1
    }
    Write-Host "==> 读订阅库 $database"
    $proxies = Build-Proxies $sqlite $database
} else {
    Write-Host "==> 没有订阅库 $database，用空的载荷" -ForegroundColor Yellow
}

Write-Host "==> 假内核有 $($proxies.Count) 个代理"

# The configuration the program changes through the controller. It starts in
# rule mode with the TUN off, and every change is written to the console so the
# run can be checked from outside.
$configState = [ordered]@{ mode = "rule"; tun = [ordered]@{ enable = $false } }
$reloads = 0

$listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, $Port)
$listener.Start()
Write-Host "==> 假内核在 http://127.0.0.1:$Port 上（Ctrl+C 停掉）"

function Get-Body($path) {
    if ($path -eq "/proxies") {
        return (@{ proxies = $proxies } | ConvertTo-Json -Depth 8 -Compress)
    }
    if ($path -eq "/providers/proxies") {
        return (@{ providers = @{} } | ConvertTo-Json -Depth 8 -Compress)
    }
    if ($path -eq "/version") {
        return (@{ version = "fake-core"; meta = $true; premium = $false } | ConvertTo-Json -Compress)
    }
    if ($path -eq "/configs") {
        return (@{ mode = $configState.mode; tun = $configState.tun; "log-level" = "warning" } | ConvertTo-Json -Depth 4 -Compress)
    }
    if ($path -eq "/connections") {
        return (@{ connections = @(); downloadTotal = 0; uploadTotal = 0 } | ConvertTo-Json -Depth 4 -Compress)
    }
    if ($path -eq "/memory") {
        return (@{ inuse = 1048576; oslimit = 0 } | ConvertTo-Json -Compress)
    }
    if ($path -eq "/traffic") {
        return (@{ up = 0; down = 0 } | ConvertTo-Json -Compress)
    }
    if ($path -eq "/logs") {
        return (@{ logs = @() } | ConvertTo-Json -Depth 4 -Compress)
    }
    if ($path -match "^/proxies/.+/delay$") {
        return (@{ delay = $Latency } | ConvertTo-Json -Compress)
    }
    if ($path -match "^/providers/proxies/.+/healthcheck$") {
        return "{}"
    }
    return "{}"
}

function Write-Answer($stream, $body, [int]$Status = 200) {
    $bytes = if ($Status -eq 204) { [byte[]]@() } else { [System.Text.Encoding]::UTF8.GetBytes($body) }
    $statusText = if ($Status -eq 204) { "No Content" } else { "OK" }
    $header = "HTTP/1.1 $Status $statusText`r`n" +
        "Content-Type: application/json; charset=utf-8`r`n" +
        "Content-Length: $($bytes.Length)`r`n" +
        "Connection: close`r`n`r`n"
    $headerBytes = [System.Text.Encoding]::ASCII.GetBytes($header)
    $stream.Write($headerBytes, 0, $headerBytes.Length)
    if ($bytes.Length -gt 0) { $stream.Write($bytes, 0, $bytes.Length) }
    $stream.Flush()
}

while ($true) {
    $client = $listener.AcceptTcpClient()
    try {
        $stream = $client.GetStream()
        $reader = [System.IO.StreamReader]::new($stream, [System.Text.Encoding]::ASCII)
        $requestLine = $reader.ReadLine()
        if (-not $requestLine) { continue }
        $parts = $requestLine -split " "
        $method = $parts[0]
        $target = $parts[1]
        # The headers end with an empty line. The length of the body is read
        # from them, so a PATCH of the configuration can be read as well.
        $length = 0
        while ($true) {
            $line = $reader.ReadLine()
            if ($null -eq $line -or $line -eq "") { break }
            if ($line -match "^(?i)Content-Length:\s*(\d+)") { $length = [int]$Matches[1] }
        }
        $body = ""
        if ($length -gt 0) {
            $buffer = New-Object char[] $length
            $read = 0
            while ($read -lt $length) {
                $count = $reader.ReadBlock($buffer, $read, $length - $read)
                if ($count -le 0) { break }
                $read += $count
            }
            if ($read -gt 0) { $body = -join $buffer[0..($read - 1)] }
        }
        $path = ($target -split "\?")[0]
        # The traffic and the memory are asked for every second, so they are
        # not written down; the rest is.
        if ($path -ne "/traffic" -and $path -ne "/memory" -and $path -ne "/logs") {
            if ($body) {
                Write-Host "==> $method $target $body"
            } else {
                Write-Host "==> $method $target"
            }
        }
        if ($path -eq "/configs" -and $method -eq "PATCH") {
            try {
                $change = $body | ConvertFrom-Json
                if ($change.PSObject.Properties.Name -contains "mode" -and $change.mode) {
                    $configState.mode = "$($change.mode)"
                }
                if ($change.PSObject.Properties.Name -contains "tun" -and $null -ne $change.tun) {
                    if ($change.tun.PSObject.Properties.Name -contains "enable") {
                        $configState.tun.enable = [bool]$change.tun.enable
                    }
                }
            } catch {
                Write-Host "==> 配置修改读不懂：$($_.Exception.Message)" -ForegroundColor Yellow
            }
            Write-Answer $stream "" 204
            continue
        }
        if ($path -eq "/configs" -and $method -eq "PUT") {
            $reloads++
            Write-Host "==> 配置重载第 $reloads 次"
            Write-Answer $stream "" 204
            continue
        }
        Write-Answer $stream (Get-Body $path)
    } catch {
        Write-Host "==> 请求没答上：$($_.Exception.Message)" -ForegroundColor Yellow
    } finally {
        $client.Close()
    }
}
