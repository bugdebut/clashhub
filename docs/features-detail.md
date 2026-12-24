# ClashHub

A GPUI Kit desktop client for managing mihomo, subscriptions, and application settings.

The project treats UI terminology as a project API: phrases such as “主菜单”, “工作区”, and “项目管理页面” map to stable IDs, source files, ownership rules, and tests.

## Requirements

- Rust toolchain managed by the project-level `rust-toolchain.toml` (`stable`, `rustfmt`, `clippy`)
- `rustup` (the toolchain file is automatically applied when entering the project with rustup enabled)
- Platform dependencies listed in the [GPUI Kit installation guide](https://gpui-kit.com/docs/installation)
- GPUI Kit version pinned in `Cargo.toml`

## Run

```bash
cargo run
```

The development profile enables `opt-level = 1` so local UI animation, scrolling, and Markdown rendering are smoother while retaining debug information. Release builds still use the normal release profile.

## Closing the window

Closing the main window does not quit the application. The icon in the menu bar (macOS) or in the system tray (Windows) keeps it alive, and its menu opens the window again or quits for real.

On macOS the Dock icon belongs to the window, so it goes away together with it: the application turns into a menu bar tool while the window is closed and becomes a regular foreground application again when the window comes back.

If the tray icon cannot be created, the application keeps the old behaviour and quits together with its last window, so it never ends up running without a way to reach it.

## Build the application bundle

`cargo run` and the bare executable always run inside a terminal, so they come with a terminal window. The application bundle is the way to run the application without one.

Every platform has a script under `scripts/`. The scripts check what they need before they build and say what to install when something is missing.

macOS:

```bash
scripts/build-macos-app.sh            # release build
scripts/build-macos-app.sh --debug    # debug build
open dist/ClashHub.app
```

The script writes `dist/ClashHub.app` with the CatHead icon (`src/icon/macos/CatHead.icns`) in `Contents/Resources` and an `Info.plist` that names it (`CFBundleIconFile`). `open` hands the bundle to LaunchServices, so no terminal window appears. It then writes `dist/ClashHub-<version>-macos-<arch>.dmg`, the image that is published: it holds the bundle next to a shortcut of `/Applications`, so the program is installed by dragging it there. The image is made after the ad-hoc signature, because the signature covers the bundle and not the image. It needs `cargo` (Rust via <https://rustup.rs>) and the command line tools of Xcode (`xcode-select --install`).

Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1          # x86_64
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Arm64   # ARM64
```

The script writes `dist/ClashHub-<version>-windows-x86_64.zip` with the executable in it, or `dist/ClashHub-<version>-windows-arm64.zip` with `-Arm64`. The executable never opens a console window (the program is built with `windows_subsystem = "windows"`), and `build.rs` embeds `src/icon/windows/CatHead-color.ico` into it as the icon of the executable and the taskbar.

The ARM64 build needs the standard library of that target (`rustup target add aarch64-pc-windows-msvc`); on an ARM64 machine it is already there. The script says what is missing instead of installing it.

Linux:

```bash
scripts/build-linux.sh               # release build
sudo scripts/install-linux.sh        # install it (to /usr/local/bin and /usr/share)
```

The build script writes `dist/clashhub-<version>-linux-x86_64.tar.gz` with the executable, the icon for the icon theme and the menu entry for the applications menu. The install script puts them in the usual places; it needs `tar` for the build and root for the install.

The Dock icon of the bare executable (without the bundle) is set at runtime through `-[NSApplication setApplicationIconImage:]`, so `cargo run` shows the CatHead icon as well.

## Toolchain policy

`rust-toolchain.toml` is the single source of truth for the project Rust channel and required components. Do not change the channel just to work around a local build issue; first check GPUI Kit compatibility and record intentional toolchain changes in `docs/technology/stack.md` and `docs/decisions/`.

Check the active toolchain with:

```bash
rustup show active-toolchain
rustc --version
 cargo --version
```

## Quality gates

```bash
scripts/check.sh                                  # macOS and Linux
pwsh -NoProfile -File scripts\check.ps1          # Windows
```

Both scripts run the four checks of the project — the formatting, the compiler, the tests and the linter — one after another and print the exit code of every one of them, so a single run shows every problem. The Windows script prepares the MSVC environment by itself, because the tests link binaries.

Do not claim a command passed unless it was actually run.

The workflow `.github/workflows/ci.yml` runs the same two scripts on macOS and on Windows for every push to `main` and to `dev` and for every pull request towards them, so a change that is green there is green on every machine. The two platforms run in parallel; the packaging workflow still runs on `main` only.

The tests of the pages live in `src/pages/render_tests.rs`: they draw the program in a window without a screen (the GPUI Kit test support, a development dependency with the `test-support` feature) and simulate the clicks, so the tests say what the user sees and what the user can do. The state of the program is built without the machine (no core, no subscription database, no files), so a test never touches the files of the developer.

## Looking at the program without your own data

`scripts/verify/` holds the tools for an isolated run: a copy of the application data directory with the automatic starts turned off, a fake core that answers with the data of the subscription database, and a script that takes the picture of a window, clicks in it and scrolls it. `scripts/verify/README.md` says how to use them.

## Checking for a new version of the program

The About page has a 检查更新 button. It asks GitHub for the newest release of the repository the program configuration names (`update-repository` in `application.yaml`, `bugdebut/clashhub` by default) and says out loud whether there is a newer version, comparing the numbers the way the core page does. When there is one, 下载并安装 downloads the file of the release that fits this computer — the name of the asset carries the system and the processor (`ClashHub-<version>-windows-<arch>.zip`, `ClashHub-<version>-macos-<arch>.dmg`) — checks it against the SHA-256 the release publishes, and installs it: on Windows the program is put in place of itself, which works because a running executable can be renamed, and it is started again; on macOS the disk image is downloaded and opened, and the program is installed by dragging it to `/Applications`, because a bundle that is replaced in place loses its signature. The replaced program is kept beside the new one until the next start and deleted then. A release that has no file for this computer says so and offers the page of the releases. The request runs on a thread of its own, so the interface does not wait for the network, and a network that does not answer is not an error: the page then says that nothing was found.

## Application data

Mihomo and future configuration files are stored outside the repository. The core directory is:

- macOS: `~/Library/Application Support/clashhub/core`
- Linux: `$XDG_DATA_HOME/clashhub/core`, or `~/.local/share/clashhub/core`
- Windows: `%APPDATA%/clashhub/core`

The program was called `yanet-clash` before it was renamed to ClashHub, so its data directory was called `yanet-clash` too. The first start after the rename moves that directory to the new name — the whole directory when the new one is not there yet, and the entries of the old one into the new one when it is — so the subscriptions, the settings and the logs of the user are not lost. The core the program started is stopped before the move, because it still points at the old directory.

The Mihomo configuration page reads the embedded `src/config/default.yaml` Mihomo fields from the top level to build Global, DNS, TUN, NTP and 外部控制 (the external controller) settings with GPUI Kit. Edits are saved automatically as sparse top-level overrides in `settings.yaml` beside the `core` directory (for example, `~/Library/Application Support/clashhub/settings.yaml` on macOS), matching the mihomo configuration structure. Legacy `mihomo.root` override files are still read and are migrated on the next save. Continuous text edits are debounced; discrete controls and reset save immediately. The outgoing network card (`interface-name`) is empty by default, so the core picks it from the system routing table; pinning a card that has no IP address makes every node fail to connect and the per-node speed test answers with HTTP 503.
The embedded `src/config/default.yaml` holds the default Mihomo configuration of the program: the global settings, the DNS, the TUN, the NTP, the external controller and the geo files. The address of the HTTP controller (`external-controller`) is the user's: it is empty by default, so the core opens no network port until it is filled in; the local socket the program talks to its core through stays the program's own and is only shown on the page. The rule sets are not part of it: a rule set belongs to the routing rule that points at it, so the program writes the `rule-providers` of the runtime configuration itself. The routing rules of the page know the kind `RULE-SET`, and the editor of such a rule asks for the settings of the set (the type — `http`, `file` or `inline` — the address, the behaviour — `classical`, `domain` or `ipcidr` — the format — `yaml`, `text` or `mrs` — the update interval in seconds and the path); the name of the set is the content of the rule. The core downloads the set itself, into the data directory, so a rule of that kind needs nothing else in the configuration. The rules about the target address (the IP ranges, the IP suffixes, the autonomous systems, the country codes and the rule sets) carry the extra parameters of the core: 不解析域名 (`no-resolve`) and 匹配来源 IP (`src`).

A new installation starts with the policy groups and the routing rules of `src/config/default_policy.yaml`, which is in the Mihomo format: the `proxy-groups` give the settings of the groups (the name, the strategy, the health check URL, the interval, the lazy mode and the icon), the `rules` give the routing rules and the `rule-providers` give the settings of the rule sets the rules point at. The members of the groups are the application's own, so every group holds the built-in group with the exit groups first. The two built-in groups (默认节点 and 漏网之鱼) are the application's own as well. An installation that already has groups or rules of its own is left alone.

The icons of a group come from four icon packs: the 离歌 pack, the 离歌 Emby pack, the Qure colour pack (`QureColor-All.json`) and the circle flags (`circle-flags.json`, the flags of the countries as SVG, named by their two-letter code). All four are shipped with the application, so the picker works without a network, and the picker can update them from their source. The set that was fetched last is merged with the one that comes with the application, so an icon pack that was added later is there even when the set was fetched before it was.

The overview page (概览) shows the report of the address the machine goes out by, read from the JSON interface of IPOK (<https://ipok.io/developers>) and presented in the colours and fields of the result page of ipok.io: the fixed tokens of the site (#16a34a emerald under 15, #22c55e green 15–49, #eab308 amber 50–69, #ef4444 red 70 and above, #94a3b8 slate for insufficient evidence) are kept in `pages/components/ip_report.rs`, so the card, the panel of the menu bar icon, the status bar and the floating window show the same risk colour. The card is compact and shows only the items and values of each section: the address, the total score in a circle (a ring filled as far as the risk goes in the colour of the band, the number inside and the band words beside it; an address without a score gets an empty circle with — and 证据不足), where the address is and the network with the flag and the badge of its use, the signal chips, 评分依据 (weighted average, hard floors, blacklists, registration country against the place, C 段 neighbours, shared users, and the names of the blacklists hit), 场景 IP 层参考 as centered cards with five solid stars (amber for those earned, faint for the rest), the verdict in a tinted pill and 机房封顶 in orange, 风险源明细 with a coloured dot, its risk value or — and the flags of every source, AI 服务地区快照与 IP 证据 and 流媒体地区参考 as centered cards with the service above a pill of its mark (✓ / ! / ✕ / ?) and words on a 10% tint of the status colour, the time it was made, and the credit of the site links back to <https://ipok.io> as its terms require. There are no explanation paragraphs (no verdict banner, consequence sentence, section notes or streaming note); the scene section is left out when there is no scene and the streaming section when no streaming service is known. The read sends Accept-Language: zh-CN,zh;q=0.9 so the country and city come back in Chinese as they do on the result page. A report kept by an older run falls back to its older lists without a use code. When the sources do not have enough to go on there is no score — the circle reads — with 证据不足 in slate, the signals say 暂无足够的现时风险证据, and scenes and streaming are left out. The report is read over IPv4, so it is about the IPv4 address of the machine. The card can be refreshed (the button turns into a spinner while it reads and says how many reads of the day are left) and a report is kept for six hours, because the interface gives an address twenty reads a day for itself; the last answer is kept between runs as well. The report is read again when the node the machine goes out by changes — the program watches that node while the main window is closed, so the risk in the panel of the menu bar icon and in the floating window follows it too.
The panel of the menu bar icon has two tabs at the top — 简报 (the IP report, the traffic and the memory, always all three) and 内核设置 (the core controls) — and, under them in a 策略组 section that fills the rest of the 618-point window, the main window's policy groups in the same order as its policy tree: 默认节点 first, the other stored groups by `position, name`, and 漏网之鱼 last; exit groups are not listed. The order and icons come from a read-only query of the `policy_groups` headers in `subscriptions.sqlite3`, cached by the database file stamp, with the runtime's `Selector` entries as a fallback when the database is unavailable or empty. Every row shows the group's 18px icon, the group name, 当前：<member> (未选择 when none; 成员 · 当前节点 when the member is an exit group) and the delay of the current member. Opening a group shows the 返回 and 测速 icon buttons (`ArrowLeft` / `Gauge`, with tooltips), the group icon and name, and its members with their delay and a ✓ on the chosen one. Both lists are virtualized with `uniform_list` (group rows 59px, member rows 48px) with the scrollbar in its own 16px right-hand gutter so it never covers content. A member that is an exit group shows its current node (the core's fixed member, else now), a secondary Gauge button that tests just that exit group and a secondary ChevronDown menu whose popup lists that exit group's nodes directly (current node checked; no separate test item) and sends `PUT /proxies/{exit}` when a node is picked. Each tested target is tracked separately so tests can run at once and only the busy button is disabled; a failed group test shows — for its members. 测速 asks the core's `GET /group/{group}/delay?url=...&timeout=...` (all members tested at once; a member missing from the answer is unreachable), publishes the records to the shared latency board (`features/node_latency/board.rs`), overlays them on the current groups and sends them to the main-window process over `window_ipc`; results the main window measures through `GET /proxies/{name}/delay` or `GET /group/{group}/delay` arrive the other way and update the panel the same way. Delays are coloured by the node-latency bands (— when none). Right-clicking the status floating window toggles the panel. On Windows the panel closes when the user presses the mouse outside it — a low-level mouse hook (started when the panel opens and stopped when it closes) treats presses inside the panel window, inside the panel's popup menus and submenus (the gpui-fast popup window chain owned by the panel window) and inside the tray icon rectangle as inside, so a panel opened from the tray hides on an outside press even though it never takes foreground activation; the other platforms keep closing the panel when it loses focus. Picking a member sends `PUT /proxies/{group}` on a host thread, shows 切换中…, updates the group at once, refreshes the groups and calls `ipok::auto_refresh`, and drops all connections when `close-connections-on-policy-change` is on. Group icons use the shared icon-picture disk cache; missing icons are fetched by two background workers sharing one HTTP client, with in-flight de-duplication, a ten-minute failure cooldown and a bounded SVG decode cache, and a missing or failed icon shows a same-sized placeholder. The host never loads the main window's `IconSet`. Reading, testing and picking never block the drawing thread, the groups state is shared through an `Arc` so one frame does not copy the list, and background results only repaint while the panel is visible; loading, empty, core-not-running and failure states are shown inside the section and failures are logged under `[panel]` (designs in `docs/designs/panel-policy-groups.md` and `docs/designs/panel-policy-groups-order-icons.md`).
The Subscriptions page downloads mihomo subscription YAML or Base64-encoded YAML, validates it, and stores plaintext files under `subscribes/` in the application data directory. A subscription must provide at least one node, either through a non-empty `proxies` list or through `proxy-providers`; an empty subscription is rejected with an error instead of being saved. Universal subscriptions (a list of `ss://`, `trojan://`, `vmess://` or `vless://` share links, plain or Base64-encoded) are converted to a mihomo `proxies` list. Lines that cannot be converted, or that use an unsupported option such as a Reality or encrypted VLESS, are skipped and counted; the rest of the subscription is kept. Subscription settings, the nodes of every subscription and the node groups are stored in `subscriptions.sqlite3`: an update refreshes the connection information of the nodes that are still there, inserts the new ones and deletes the ones the subscription no longer has. Each subscription card shows how many nodes it has and when it was last updated. A subscription that is about to end (within seven days) says so with a 即将过期 badge right after its name on the card. A subscription request may take 30 seconds; the connection to the host may take 10. The User-Agent of a new subscription is `clash.mate`; it can be changed in the add bar and in the edit dialog, and every subscription keeps its own. A subscription can also be kept out of the automatic update on its own: the edit dialog has an 自动更新 switch, and a subscription that has turned it off shows a crossed out refresh icon after its name on its card and is left alone, even while the program-wide 定期更新订阅 switch is on.

After each Mihomo settings save, reset, or subscription change, the application writes `runtime.yaml` to the application data directory. The writing happens on a worker thread, so the interface stays responsive, and the core is told to read the file again when it runs, so a change takes effect right away. It merges the custom Mihomo configuration with the `proxies`, `dns.proxy-server-nameserver`, and `dns.proxy-server-nameserver-policy` fields of all enabled subscriptions. Each enabled subscription becomes one proxy provider named after the subscription (`proxy-providers.<name>` with `type: inline`), so the core keeps the nodes of one source together; the nodes stay out of the top-level `proxies` list, which only holds the nodes the user wrote in the Mihomo configuration page. Each provider carries a `health-check` block with the test URL and timeout from the program settings; its `enable` is off, so the core only tests the nodes when the application asks for it. When no `proxy-server-nameserver-policy` is configured, one is generated from the domain-type `server` values of the proxies, mapped to the `proxy-server-nameserver` list. `runtime.yaml` is derived and can be deleted safely.

The nodes live in the application database (`subscriptions.sqlite3`): their connection information, the groups they belong to and the delay of their last speed test. The node page lists them from the database and takes the live information from the core; the last measured delay of every node is kept in the database as well, so the node page and the node group page show it right away, also while the core is not running. Renaming a subscription or changing its node prefix therefore needs a core restart; the page reports a missing provider until then. The 测试延迟 button on the node page tests every node of the selected subscriptions through `GET /proxies/{name}/delay`, ten at a time (a node only in a provider falls back to `GET /providers/proxies/{provider}/{node}/healthcheck`), publishes the results to the shared latency board and updates the node tags on every page and in the panel; right-clicking a single node still runs that node's delay test (`GET /proxies/{name}/delay`).

The node page lists the nodes in a table: the node name, the delay (green under 100 ms, orange up to 500 ms, red above it, `error` when the node could not be reached), the subscription the node belongs to, the protocol (`Vless`, `Shadowsocks`, …) and what the core says the node can carry (the columns UDP, UOT, XUDP, TFO, MPTCP, SMUX and 存活). The delay is the latest record of the shared latency board when there is one, otherwise the one the core measured last, read from `GET /proxies`; the delay stored in the database is used when the core has not measured the node. Latency results measured through the delay interface — from the node page, the policy-group page, or the panel — are shared through the latency board, so a result measured in any view shows in every page and in the panel, with a newer `at_ms` winning over an older one. The delay is plain text — while a node is being tested its cell shows a grey 测速中… — and the node alone is tested from the right-click menu. The name and the delay columns are sorted by clicking them, and the keyword box above the table filters the rows. The table scrolls virtually, so the number of nodes does not slow it down. The capabilities come from the running core (`GET /proxies`), so they are missing while the core is not running. An exit group shown as a card uses the same layout: the group name with the delay of the node it has picked, and underneath the node the group currently uses and the group type (手动选择 / 自动选择 / 自动回退 / 负载均衡).

The log page has two tabs. 程序日志 shows the log file of the program and the files that were rotated away; the rules of the rotation are set in the program settings. 内核日志 shows the live log of the core, read over the WebSocket interface of the core (`GET /logs?format=structured`, see <https://wiki.metacubex.one/api/#logs>): every line carries the time, the level and the text. The collection can be paused — the connection to the core stays open while it is paused, so nothing is lost when it goes on again — and each tab is refreshed on its own. The newest line is on top. The core does not send its log to a new subscriber, so the lines that came before the connection are taken from the log file of the core (`logs/mihomo.log`); that is also where the lines of a restarted core come from. The WebSocket client is part of the program: it speaks to the core over the same local socket the rest of the program uses, falls back to the address of the controller, checks the handshake, and connects again when the core drops the connection, which it does whenever it reloads its configuration.

The Core management page shows the installed mihomo version, starts, stops, and restarts the core, and can display `runtime.yaml` read-only. Starting validates the configuration with `mihomo -t` first. Core output is appended to `core/mihomo.log`. The core keeps running after the application closes; the application records its PID in `core/mihomo.pid` and reattaches to it on the next launch only when the executable path matches exactly. Before starting, the application downloads the `geoip.dat`, `geosite.dat`, `country.mmdb`, and `ASN.mmdb` files that mihomo needs into the application data directory, unless they already exist and are non-empty. The ASN database is what the rules that match an IP by its autonomous system (`IP-ASN`, `SRC-IP-ASN`) read; the core downloads it by itself when it is missing, but that download comes from GitHub and can hang, which would hold up the check before a rule is saved. Each file is written to a temporary path and renamed only when complete, so a failed download never leaves a partial file. Downloads come from `testingcf.jsdelivr.net` (about 38 MB in total); if that host is unreachable, startup fails and the page shows the file name and reason. The "start with the application" switch is off by default. The page also has the service that runs the core as an administrator: it says whether the service is installed and whether it is running, and it can install it, restart it (the service stops the core it runs and starts it again) and remove it. When the program starts, the host tries once in the background to restart the service when it is installed: a running service is told to restart (it stops the core it runs and starts it again), and an installed helper that is not running is first started without elevation when possible (Windows checks that the task still points at the current program; macOS tries `launchctl kickstart`), then told to restart; failures only go into the log. The "退出程序时也退出内核服务" switch stops both the core and the core service when the program quits; it is off by default. The service is told to quit: it stops the core it runs and then goes away itself (on Windows it is a scheduled task, so the task stops with the process and no administrator password is needed; on macOS the service leaves launchd by itself, so launchd does not start it again).

The Program Settings page reads the embedded `application` section and persists sparse overrides to `application.yaml` in the same application data directory. `theme` names the color scheme that is used — one of the schemes GPUI Kit ships with (<https://github.com/longbridge/gpui-kit/tree/main/themes>, `macos-classic` by default); a scheme carries a light and a dark theme, and `theme-mode` says which of the two is used (`system` follows the appearance of the system). The values the application used before the schemes had names (`system`, `light`, `dark`) still work: they are rewritten to the default scheme and the mode they name. The Program Settings page picks the scheme with a select: every scheme shows a preview of its colors, and hovering its row — the whole row, not only the name — shows the scheme right away, so the choice can be made by looking at it; leaving the row or the list puts the scheme that is set back. The list holds only the schemes that have the mode in use (dark mode lists the schemes with a dark theme, light mode the ones with a light theme), and a scheme with only one of the two modes cannot switch between them, so the light/dark button in the top right and the mode dropdown are disabled for it. Otherwise the button in the top right switches between the light and the dark theme of the current scheme. `silent-launch` starts the program without opening the main window — the menu bar icon is then the only way into it. `auto-launch` is not implemented yet (registering a login item needs administrator rights), so its switch is greyed out and says so. Subscription settings for periodic update, update interval, and post-update core restart are also persisted there; the periodic worker updates the subscriptions that are due, and when `subscription-restart-core` is on the core is restarted after the round, so the new nodes take effect.

The Policy Groups page (分流策略) holds the three layers of the traffic in one place: a routing rule matches a request and sends it to a policy group, the policy group picks an exit group, and the exit group holds the nodes. The page has four tabs, in the order the traffic flows: 路由规则 (routing rules), 策略组 (policy groups), 出口分组 (exit groups) and 策略视图 (the policy view).

The 出口分组 tab keeps named groups of nodes, the exit layer of the traffic. A group holds conditions that look at the node name, the protocol or the subscription; the conditions combine with 全部满足 (AND) or 任一满足 (OR) and are configured in a dialog with dropdowns and inputs. Comparisons ignore case. A group card can be expanded to list the nodes it picks, has a right-click menu (编辑出口分组 / 禁用出口分组 / 删除出口分组) and can be dragged into another place in the order. The groups live in `subscriptions.sqlite3` together with the nodes.

The group cards of the 出口分组 and 策略组 tabs use the layout the proxy clients use: the icon of the group on the left (drawn big; a group without an icon keeps the place of one, so the names line up), the name in large bold next to it, and underneath the type of the group (手动选择 / 自动选择 / 自动回退 / 负载均衡) with the node the group currently uses — the core reports which member every proxy group points at, and a load balance group spreads the traffic over its nodes instead of picking one.

The conditions of an exit group look at one property of a node (the name, the protocol or the subscription) and compare it with a value; the name can also be matched with a regular expression (the operator 正则匹配), which is how the preset groups pick their nodes — a regular expression that cannot be compiled is refused before the group is saved, and the page says which condition it is. The program ships with a list of exit groups in `src/config/default_exit_groups.yaml` (the regions, the line types, the rate multipliers and the uses — one regular expression each). A new installation starts with them; an installation that already has exit groups of its own gets them from the 导入预置分组 button on the 出口分组 tab, which adds the ones the machine does not have yet and leaves the ones it has alone. They are ordinary groups once they are in the database: they can be renamed, their conditions changed, disabled and deleted.

Every enabled exit group also becomes a proxy group of the core: the group name is the proxy group name, the members are the nodes its conditions pick, and the type (手动选择 / 自动选择 / 自动回退 / 负载均衡) with its parameters (test URL, interval, tolerance, lazy mode, load balancing strategy) is set in the group editor. An exit group and a policy group can also be given an icon: the icons come from the 离歌 icon pack (<https://github.com/lige47/lige_icon>), the two icon files are shipped with the application and can be updated from the icon picker, which searches them by name and lists them by the folder their address ends with (countries, airports, programs, Emby …). The icon is written into the proxy group of the core as its `icon` field, so the clients of the core show it. The core can therefore use the groups; see <https://wiki.metacubex.one/config/proxy-groups/>. A group without matching nodes, or with a name a node already uses, is left out with a warning, because the core refuses to start with such a group. The built-in exit group 兜底 is not stored: it holds every node, is a 手动选择 group, and is always the last card of the 出口分组 tab.

The 策略组 tab keeps the routing groups of the core. Unlike an exit group, whose members are picked by conditions, a policy group names its members by hand: whole exit groups and single nodes, in the order the user picked them. Every policy group also holds `DIRECT` and `REJECT`, so the core always has a way out and a way to block; those two are added when the members are expanded and are never stored as members. The members are stored by id, so renaming an exit group or a node does not break them; a node that is gone simply contributes nothing. The expanded card shows the members as node cards, the same cards the node page uses, and an exit group member shows the nodes of that group under its name.

Every enabled policy group also becomes a proxy group of the core, with the picked members and `DIRECT` and `REJECT` as its members. A picked exit group is named by its own proxy group, so the core nests the groups instead of listing the same nodes twice; an exit group that did not become a proxy group is left out with a warning. A policy group with a name a node, an exit group or another policy group already uses is left out with a warning, because the core refuses to start with such a group. The policy groups live in `subscriptions.sqlite3` next to the exit groups.

The 路由规则 tab sends the traffic it matches to a policy group. A rule reads `TYPE,VALUE,TARGET` in the mihomo rule format (<https://wiki.metacubex.one/config/rules/>); the page offers the types that need nothing but a content and a target (完整域名 / 域名后缀 / 域名关键字 / 域名正则 / GeoSite 集合 / IP 网段 / 国家代码 / 目标端口 / 来源端口 / 进程名 / 用户 ID / 网络协议 / 匹配所有), and the nested forms (`AND`/`OR`/`NOT`) are not offered; the rule sets (`RULE-SET`) are offered, with their own settings (the type, the address, the behaviour, the format, the update interval and the path), and the name of the set is the content of the rule — the names that are in use are offered under the content field, so one is picked instead of typed; the rules about the target address carry the extra parameters of the core (`no-resolve`, `src`). The rules are tried from the top down, so the order the user arranges them in is the priority; a rule can be disabled, which keeps it in the list but leaves it out of the runtime configuration. A rule points at a policy group by its id, so renaming a policy group does not break it; a policy group that a rule points at cannot be removed or disabled, because the core refuses to start with a rule that names a proxy group it does not have.

When the runtime configuration is generated, a reference to something that does not exist any more is left out with a warning, so the core never receives a proxy or a rule it cannot resolve: a policy group member whose node or exit group is gone, and a rule whose target policy group is gone or did not become a proxy group.

The 策略视图 tab draws the whole policy as a sankey diagram, from left to right in the order the traffic flows: the routing rules that match, the policy groups they send the traffic to, the exit groups those policy groups lead through and the node every exit group points at (the single nodes of a policy group are nodes of the diagram as well, not one node that counts them). The whole chain is drawn: the diagram follows a chain through the groups it holds until it reaches a node, so a chain never stops in the middle, and the ribbon from an exit group to its node is drawn once however many policy groups share that exit group. A switch shows only the chains that carry connections right now, and those are drawn whole as well. The link widths say how many connections there are, not how much traffic there is. Each policy group has a colour of its own and the nodes on its path share it, so a flow can be followed across the diagram; a node that belongs to no single flow (an exit several groups share, or a rule pointing straight at `DIRECT` / `REJECT` / 兜底) stays neutral. Hovering a node, its name or the flow between two nodes answers the pointer: the hovered flow stays bright while the others fade, and the tooltip shows the rules that hit a policy group (or what a flow carries).

The same tab moves a configuration between machines: the 策略管理 window has the 导出 and 导入 buttons (导出 writes the routing rules, the rule sets, the policy groups, the exit groups and the geo settings to a plain YAML file — the current configuration or any configuration that was saved before — and 导入 reads one back; without a name the imported configuration is named after the file it came from and the time of the import). An imported configuration is not applied right away — it waits in the 分流策略管理 dialog, where the current configuration can also be saved and any saved one can be applied. The first entry of that list is the built-in 默认策略: the policy groups, the routing rules and the rule sets the program ships with (`src/config/default_policy.yaml`). It has no file, so it cannot be deleted, but it can be exported, and applying it replaces the groups and the rules of the machine — the core is asked about the result first, as with every other change to the policy. The rules can name geo sets (`GEOSITE`, `GEOIP`, `IP-ASN`), and those are read from the geo files the current configuration points at, so an import whose geo settings differ from the current ones shows the difference and asks which side to keep for each setting before it goes on. The geo settings of a file are the ones the geo files need: `geodata-mode` (dat or mmdb), `geodata-loader`, `geo-auto-update`, `geo-update-interval` and the download addresses of the four geo files (`geox-url`). The rule sets of a file are in the section `rule-providers` ✓, by their name ✓, and the rules point at them by that name ✓ — the same names the core reads ✓. A file of an older build ✓, which keeps the settings of a set in the rule itself ✓, is still read ✓. Applying a configuration is checked by the core (`mihomo -t`) first, like every other change to the policy. References to something that no longer exists are left out of the diagram and counted below it.

Before a node group, a policy group or a routing rule is saved, the application builds the runtime configuration the change would produce and asks the core whether it accepts it (`mihomo -t` on a temporary file in the application data directory). The check runs on a worker thread, so the page stays responsive and the editor shows 校验中… while it runs. When the core refuses the configuration the change is not saved, and the editor shows the reason the core gave, for example `内核校验未通过：ProxyGroup 香港: duplicate group name` or `内核校验未通过：rules[0] [GEOSITE,55,兜底] error: load GeoSite data error, … list 55 not found in geosite.dat`. A core that is not installed is not checked, and the change is saved as before.

The core's RESTful interface is reached over a local socket: `mihomo.sock` in the application data directory on macOS and Linux, a named pipe on Windows. The application writes the path into `runtime.yaml` itself and talks to the core through it alone — every request, the node list, the speed tests, the configuration reload and the WebSocket streams. The core therefore opens no network port for the interface: the HTTP address (`external-controller`) is not written into the runtime configuration and is no longer offered on the Mihomo settings page; an installation that still carries it is cleaned up when it is read, and the program says in the log that the address was ignored.

On startup, overrides are recursively merged with the defaults. Runtime YAML removes null and empty values while preserving `false` and `0`; the file is applied to a running mihomo process by the program itself (the core is told to read it again), and the 重新加载运行时配置 button on the Core management page does the same after the user edited the file in the editor of the system (the file is read back, so the change is kept for the next time the runtime configuration is written).

## Multi-page architecture

- `src/ui/` contains shared shell regions: main menu, sidebar, workspace host, and status bar.
- `src/pages/` contains separate page modules. Each page has a stable ID and dedicated source file.
- `src/app.rs` owns the currently selected page.
- `src/ui/sidebar.rs` groups navigation into top-level pages and collapsible Debug/Settings groups.
- `src/ui/workspace.rs` is only a full-size page host without padding. It delegates page rendering to `src/pages/mod.rs`; each page owns its padding.
- `src/features/` (add as needed) should hold reusable business capabilities shared by multiple pages.

## UI language / lookup

| User phrase | ID | Source |
|---|---|---|
| 主菜单 | `shell.main_menu` | `src/ui/main_menu.rs` |
| 左侧导航 / 侧边栏 | `shell.sidebar` | `src/ui/sidebar.rs` |
| 工作区 | `shell.workspace` | `src/ui/workspace.rs` |
| 状态栏 | `shell.status_bar` | `src/ui/status_bar.rs` |
| 概览页 / 首页 | `page.dashboard` | `src/pages/dashboard.rs` |
| 代理 | `page.proxy` | `src/pages/proxy.rs` |
| 订阅 | `page.subscriptions` | `src/pages/subscriptions/mod.rs` |
| 节点 | `page.nodes` | `src/pages/nodes.rs` |
| 分流策略 / 策略组 / 路由规则 / 出口分组 / 策略视图 | `page.policy_groups` | `src/pages/policy_groups/mod.rs` |
| 连接 | `page.connections` | `src/pages/connections.rs` |
| 日志 | `page.logs` | `src/pages/logs.rs` |
| 测试 | `page.tests` | `src/pages/tests.rs` |
| 程序配置 | `page.settings` | `src/pages/settings/mod.rs`, `src/pages/settings/application_settings.rs` |
| 规则配置 | `page.rules` | `src/pages/settings/rules.rs` |
| 内核管理 | `page.core` | `src/pages/settings/core.rs` |
| Mihomo 配置 / 全局设置 | `page.mihomo` | `src/pages/settings/global_settings.rs` |
| 关于 | `page.about` | `src/pages/about.rs` |
| 初始化页 / 核心下载 | `page.initialization` | `src/pages/initialization.rs` |
| 项目管理页面 | `page.projects` | `src/pages/projects.rs` |
| 任务中心 | `page.tasks` | `src/pages/tasks.rs` |

See `docs/ui-map.md`, `docs/architecture.md`, and `AGENTS.md`.

## Agent workflow

For non-trivial tasks, agents must follow **规划 → 设计 → 编码 → 测试 → 文档**. See `AGENTS.md` and `docs/agent-workflow.md`.

## Repository

The project is a Git repository on the `main` branch. Build output (`target/`, `dist/`), runtime data (`core/`, `subscribes/`, `*.sqlite3`) and editor directories are ignored; `.gitattributes` keeps text files at LF in the repository and marks the binary ones.

Commits made by an agent use the subject `<type>(<scope>): <subject>`, add a line to the `Unreleased` section of `CHANGELOG.md`, and carry the trailer `Co-Authored-By: Claude Code <noreply@anthropic.com>`. That trailer is what tells an agent commit apart from a commit written by a person. The `commit-msg` hook in `.githooks/` checks the subject format and the staged changelog for commits that carry the trailer; commits without it are not checked.

The hooks are enabled by repository-local configuration. In a fresh clone, run:

```bash
git config core.hooksPath .githooks
```

See `CONTRIBUTING.md` for the types and scopes in use.


## Introducing a new technology

Before adding or replacing a framework, runtime, database, UI library, build tool, or test tool, follow [`docs/technology/README.md`](docs/technology/README.md) and complete [`docs/technology/technology-change-checklist.md`](docs/technology/technology-change-checklist.md). Keep [`docs/technology/stack.md`](docs/technology/stack.md) current.
