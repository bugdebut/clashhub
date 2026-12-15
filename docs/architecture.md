# Architecture

## Two-layer UI architecture

```text
main.rs
└── app.rs                              App state: navigation, initialization, settings, background tasks
    ├── ui/shell.rs                     Shared shell composition
    │   ├── ui/main_menu.rs             Title bar and theme toggle
    │   ├── ui/sidebar.rs               Hierarchical page navigation
    │   ├── ui/workspace.rs             Full-size page host only
    │   │   └── pages/mod.rs            Page enum and dispatch
    │   │       ├── pages/dashboard.rs
    │   │       ├── pages/initialization.rs
    │   │       ├── pages/subscriptions/mod.rs    Subscription file manager
    │   │       ├── pages/settings/mod.rs            Program settings dispatcher
    │   │       ├── pages/settings/application_settings.rs Application YAML settings form
    │   │       ├── pages/settings/core.rs           Core version management
    │   │       ├── pages/settings/global_settings.rs YAML-driven Mihomo form
    │   │       ├── pages/settings/release_modal.rs  Core release picker with Markdown notes
    │   │       └── pages/settings/state.rs          Settings UI state
    │   └── ui/status_bar.rs
    └── features/
         ├── application_config/          Application YAML defaults, overrides, and the color scheme
         ├── color_schemes/               The color schemes GPUI Kit ships with (a light and a dark theme each), read from the bundled theme files
         ├── config_support/              Shared YAML merge/diff/prune/atomic-write helpers
         ├── core_manager/                Core installation, updates, update checks, geodata pre-download, and process control (PID record, start/stop, identity check)
         ├── mihomo_config/               Flat Mihomo YAML schema, sparse persistence, runtime merging, and the names, explanations and platform scopes of the options
         ├── runtime_config/              Builds runtime.yaml from custom config and the nodes in the database (one proxy provider per subscription, ADR 0018; local controller socket, ADR 0020 and ADR 0036; proxy groups from the node groups and the policy groups, ADR 0021 and ADR 0022)
         ├── mihomo_controller/           Reads the secret and the local socket from runtime.yaml; talks to the core through that socket alone (ADR 0036); node list via GET /providers/proxies; what the core says about every proxy via GET /proxies (the newest measured delay ✓, the capabilities udp/uot/xudp/tfo/mptcp/smux/alive ✓, and for a group its now ✓, fixed ✓ and emptyFallback ✓); per-node speed test via /proxies/{name}/delay and group test via /providers/proxies/{name}/healthcheck (WHATWG encodeURIComponent rules, ADR 0015; 503/400 mapped to readable reasons, ADR 0017); the member every group points at is read on its own (only `now` is kept, the members and the history are skipped, so the answer is not read into a tree of values and cloned); the running configuration is parsed once and kept until the file changes
         ├── network_interfaces/          The network interfaces of the computer, read from the system, for the settings that pick the outgoing interface
         ├── exit_check/                 The exit check: the sites that are asked which address they see, the requests through the proxy port of the core, and the summary of the answers (ADR 0029)
         ├── handshake/                  The time the connection to a site takes: the tunnel through the proxy and the TLS handshake with the site, measured with rustls the way other clients measure their delay (ADR 0032)
         ├── flags/                      The flags of the countries, drawn from the SVG of the rs-grid-icons crate and kept once drawn (ADR 0030)
         ├── unlock_check/               The unlock check: the services that are asked whether they are available here, how each one is asked, and how the answer is judged (ADR 0031)
         ├── node_latency/                The latency result shown on the node page (measurement is done by the core)
         ├── node_groups/                 Exit groups: named groups of nodes chosen by conditions; the groups live in the database with the nodes and become proxy groups of the core (ADR 0021); the built-in 兜底 catches every node
         ├── policy_groups/               Routing groups whose members are picked by hand (exit groups or single nodes); every group holds DIRECT and REJECT (ADR 0022)
         ├── policy_presets/              Saved configurations of the policy: the plain YAML file format, the geo settings and the DNS section a configuration depends on (never the nameservers the program writes from the nodes), and the files in the policies folder
         ├── routing_rules/               The rules that send the traffic they match to a policy group, in the mihomo rule format; the order is the priority (ADR 0023)
         ├── core_check/                  Asks the core whether it accepts a runtime configuration, by writing it to a temporary file and running `mihomo -t` (ADR 0024)
         ├── core_ws/                     The WebSocket client the streams of the core are read over (the handshake of RFC 6455, the text frames and the ping); it knows nothing about what the messages mean
         ├── core_logs/                   The live log of the core, read over `GET /logs`; the shape of a line and the ones that arrived
         ├── core_stats/                  What the core reports about itself: the active connections (`GET /connections` ✓ and the connections that are gone ✓), the traffic (`GET /traffic`) and the memory (`GET /memory`), each in its own reader
         ├── core_service/                The service that runs the core as an administrator, because the TUN interface can only be made by one: a launchd daemon (macOS) or a scheduled task (Windows) that the program installs once (the system asks for the password then and remembers it) and talks to over a unix socket or a named pipe (start, stop, restart, quit)
         └── subscription_manager/        Subscription download/validation plus the SQLite catalog (subscriptions, nodes, node groups, policy groups)
```

## Feature dependency direction

```text
mihomo_config ──► runtime_config ──► subscription_manager ──► config_support, core_manager
app.rs ──────────► runtime_config
```

- `runtime_config` must not depend on `mihomo_config` or `app.rs`; it receives the custom config as a `serde_yaml::Value`.
- `mihomo_config` calls `runtime_config::regenerate` after a successful save, so `runtime.yaml` follows `settings.yaml`.
- `app.rs` calls the same entry point after subscription add, update, enable/disable, edit, and delete.
- `core_manager/geodata.rs` has no GPUI or `App` dependency. `app.rs` runs it on the start worker before runtime generation and `mihomo -t`; a download failure stops the start, so the core never runs on partial data. The list holds the geo data and the mmdb databases the core reads, including `ASN.mmdb`, which the rules that match an IP by its autonomous system need (ADR 0025).
- `core_manager/process.rs` has no GPUI or `App` dependency. `app.rs` owns `CoreRunState`, runs start/stop on background threads, and reports results back to the UI thread.
- `core_manager/download.rs` installs a release in two steps: the archive is unpacked beside the core (`core/mihomo.new`) and the core is replaced by a rename inside that directory, so a broken download or archive leaves the installed core untouched. The rename waits while the file is busy — Windows will not write over a running program (os error 32) — and the core is stopped first through `core_manager::stop_managed_core`, which asks the service to stop the core it runs. The installer reports whether it stopped the core, and `app.rs` starts the core again, so the new version takes effect at once and a failed install does not leave the user without a core.
- `pages/settings/core.rs` never touches processes directly; it calls `App` methods (`start_core`, `stop_core`, `restart_core`, `open_runtime_config`).
- Navigation to `page.core` goes through `App::enter_page`, which refreshes the installed version and core state.
- `features/node_groups` owns the exit group model, the condition evaluation and the validation; it depends on the node list type but not on the page. `pages/policy_groups/exits.rs` only presents it.
- `features/policy_groups` owns the policy group model, the member expansion (which adds `DIRECT` and `REJECT`) and the validation.
- `features/network_interfaces` owns the list of the network interfaces of the computer: it reads them from the system (`getifaddrs` on unix) with their addresses, and keeps them in a global, so the settings page can offer them in a dropdown and read them again when the user asks for it. It knows nothing about the core; the page only presents the list.
- `pages/settings/interface_picker.rs` owns the dropdown of a network interface: a searchable list of the interfaces the core can go out through, with the address of each one next to its name. The settings of the core are the truth: the dropdown is brought in line with them every time the page is drawn.
- `features/exit_check` owns the exit check: the sites that are asked, the requests through the proxy port of the core, and the answers (ADR 0029). The requests are made on a thread of its own, and the answers are kept in a global, so the page only presents them.
- `features/flags` owns the pictures of the country flags: they are drawn from the SVG of the `rs-grid-icons` crate, because the emoji of a flag cannot be drawn everywhere (ADR 0030). A flag is drawn once and kept.
- `features/unlock_check` owns the unlock check: the services that are asked, the ways each one is asked, and the verdicts the answers are turned into (ADR 0031). The service list comes from unlock-check (MIT) and is kept in `services.rs`; the requests are made on a thread of its own and every answer goes into a global as it comes in, so the page only presents them.
- `features/icons` owns the icon set (the 离歌 pack, the 离歌 Emby pack, the Qure colour pack and the circle flags, four files read as one), the update of it from its source and the local cache of the icon pictures; the SVG icons are drawn by the renderer of the framework and kept, so they are not drawn again in every frame. The icons are remote images, and the desktop GPUI has no HTTP client, so the pictures are fetched by this feature and kept in the application data directory. The set is read when the main window opens (`tray::open_main_window_and`) and dropped when it closes, because only the icon picker of the main window reads it (`docs/plans/menu-bar-speed-floating-memory.md`).
- `features/routing_rules` owns the rule model, the rule types and the line the core reads. A rule points at a policy group by its id; `runtime_config` resolves the id to the name the core knows. The built-in exit group 兜底 is not stored, but it is a target the rules can point at, so `runtime_config` resolves its id too. The rule kinds are the ones mihomo reads in the simple `类型,内容,目标` form, grouped by what they match (ADR 0025).
- `features/ipok` owns the report of the address the machine goes out by: it reads the JSON document of <https://ipok.io/developers> and turns the fields into the words the card shows, so no window has to know what the interface says. The document is read with `Accept-Version: 1` to pin the contract, every field is optional and a field the program does not know is ignored — the interface adds fields without telling the version, and the answer of one real read carried seven the documentation never named. The interface gives an address twenty reads of the day for asking about itself, so the last answer is kept in the data directory and picked up by the next run, a report lives six hours, a read on its own waits a minute after the one before it, and the last two reads of the day are left for the button on the card; a change of the way out that is held back is remembered rather than dropped, and read as soon as it is worth reading. The read happens on a thread of its own and its answer is waited for (a oneshot channel), never polled for: polling wakes the program up again and again, and every wake-up makes the windows draw again, which piles up the surfaces on the GPU side. The flag of the place is not in the document — it follows the country code IPOK gives, and `features/flags` draws it from its icon set at the size it is shown in. The presentation follows the result page of ipok.io: its fixed colour tokens and thresholds live in `pages/components/ip_report.rs` (design in `docs/designs/ipok-report-sync.md`), so the overview card, the panel of the menu bar icon, the status bar and the floating window take the same colours and bands, and the new fields of the document (signals, verdict, scene stars, source rows, media, usage code, native comparison) are parsed with `#[serde(default)]` while an older cached report still renders from its older lists.
- `features/logging` owns the log of the program: the logger behind the standard `log` facade (ADR 0027), the files the lines are written into, the rules they are rotated by and the reading of them back. The shape of a line is written there and nowhere else, so the log page can rely on it.
- `features/core_logs` owns the shape of a line of the core's log: the time of the line (the date and the time of day, so the lines sort by the time), the level and the text. The file of the core and the stream of the core are read into the same shape.
- `features/core_ws` owns the WebSocket client. `features/core_logs` and `features/core_stats` read the streams of the core over it, and each of them knows what the messages of its own stream mean. The client does not depend on them, and they do not depend on each other.
- The report of the address the machine goes out by is a global (`features::ipok::IpReportState`), not a part of a window's state: the panel of the menu bar icon shows it too, and that panel is a window of its own. The reading of it belongs to the program as well (`features::ipok::IpReportReader`), so the report keeps being read and keeps following the node while the main window is closed. The exit of the core is watched the same way: once a minute the core is asked which member every group points at, on a narrow road that keeps only that member, so the answer of the core is not read into a tree of values and cloned again. A node the user picks does not wait for that watch — the program asks for the report as soon as the core says the member changed — so the watch is only there for the groups that pick their own node, and it is a minute rather than half of one because each look is a request and a wake-up the machine would otherwise not have.
- `features/core_service` owns the service that runs the core as an administrator. The kernel management page can install the service, restart it (the service stops the core it runs and starts it again ✓) and remove it (the system asks for the administrator password each time), so the user does not have to wait for the program to need it. The TUN interface can only be made by one, so a core with the TUN on is started by the service (a launchd daemon on macOS) instead of by the program; the program installs it once (the system asks for the password then and remembers it) and talks to it over a unix socket, which takes only the commands start, stop, restart and quit. The quit command stops the core the service runs and then the service itself, so that quitting the program leaves neither the core nor the service behind (on Windows the scheduled task stops with the process, on macOS the service leaves launchd by itself). The service is the program itself with `--core-service`, so there is no second program to install.
- `features/app_update` owns the check for a new version of the program itself and the download of it. It reads the newest release of the repository the configuration names (`update-repository`, `bugdebut/clashhub` by default) together with the assets of the release, picks the asset this computer can install by its name (the build scripts name a file after the program, the version, the system and the processor), and hands the download to `install.rs`: the file is written beside the data directory under a name of its own, renamed when it is whole, checked against the SHA-256 the release publishes, and only then installed. Windows replaces the program by renaming the running executable and starting the new one; macOS opens the disk image instead of replacing the bundle, because a bundle replaced in place loses its signature. It also names the page that takes a policy to the policy-share issue form of the same repository (`policy_share_page`), so the button on `page.policy_groups` follows the repository the configuration names instead of a hard-coded one. The pages only present it: `page.about` drives it and shows how far the download has come.
- `features/core_stats` owns the shape of the connections, the traffic and the memory of the core, and the readers that keep them up to date. The core only reports the connections that are alive ✓, so the reader keeps the ones that are gone ✓ (the last 500 ✓), and the connections page shows them under a tab of their own ✓. The pages only present them. The traffic and the memory are read in the background all the time, not when a page is opened, so the samples are already there when the page opens; the reader reads the address of the controller again on every attempt, so it finds the core again after the core has been restarted.
- `features/core_check` owns the temporary configuration and the `mihomo -t` run. `runtime_config` builds the configuration the change would produce; the check asks the core whether it accepts it (ADR 0024). The exit groups, the policy groups and the routing rules all go through this check before they are saved. It reuses the strategy and parameter types of the exit groups, so both kinds of group behave the same in the core. `pages/policy_groups/` only presents it.
- A subscription is a link, or a file on this computer. The link of a local subscription starts with `file://`, and `subscription_manager::download` reads that file instead of making a request, so adding, updating and refreshing a local subscription all go through the same code. The subscription database keeps the link as it is, so a local subscription is told apart from a remote one at any time.
- `runtime.yaml` is a derived file in the application data directory. Deleting it does not affect `settings.yaml`, `application.yaml`, or subscription data.
- `application.yaml` holds the preferences of the program itself: the colour scheme, the mode, the speed-test settings and the sort order of the node list. The sort is stored as a word (`name-ascending`); the module that owns the sort gives the word its meaning, so the configuration module does not have to know what a node sort is. A word that is not known falls back to the default, because the file can be edited by hand.
- `subscriptions.sqlite3` is the catalog: subscriptions, their nodes, the node groups and the policy groups. The nodes are the single source of truth for the node list, the runtime configuration and the groups (ADR 0020). It also remembers when the periodic update last ran, because that round is one for the whole set and not one per subscription.
- A subscription brings its nodes into the runtime configuration when it is turned on, its traffic is not used up and its time is not over (`Subscription::takes_part`). The node page uses the same rule, so the list it shows and the configuration the core runs agree on which nodes exist — otherwise the page would report nodes as missing from the core that were left out on purpose.

## Process model

The executable plays one of three roles, taken from its arguments (`role.rs`, ADR 0049):

- **Host** (no flag): the long-lived program. It keeps the tray / menu bar icon, the floating window, the panel, the system proxy guard, the IP report reader, the stats readers they show, the log files, the configuration it reloads when the window process saves it, and the managed core whose output pipes it owns.
- **Main window** (`--main-window`): started on demand by the host, one child per main window. It owns the GPUI main window, `App`, every page and the window-scoped tasks; closing the window ends this process, so everything it allocated (including the Metal/IOAccelerator heap) is released by the system. The host and child talk over the child's stdin/stdout as one JSON object per line (`window_ipc.rs`); the host supervises it in `window_process.rs` and the child's window lives in `main_window.rs`.
- **Core service** (`--core-service <data_dir>`): the elevated service that runs the core as root (macOS) or with the highest rights (Windows).

Ownership across the process boundary: the window process is the only writer of `application.yaml`/`settings.yaml` while it runs (the host sends a floating-window position through IPC instead of writing itself); the host is the only writer of the log files (the window process forwards its lines over the pipe), the only caller of IPOK, the only process that applies the system proxy, and the only process that starts the managed core (so the core's output goes into the host log and it keeps running after the window closes). The platform differences are handled in `main.rs`, `main_window.rs` and `tray.rs`: on macOS the host is always an accessory application without a Dock icon and the child is the regular foreground application with the Dock icon; on Windows/Linux the host stays in the tray and the child owns the taskbar window.

## Ownership

- `main.rs`: role dispatch, framework initialization and host startup. On macOS the host always starts with the accessory activation policy (windowing "headless"); the Dock icon belongs to the main-window child. A silent start opens no main window, so no child process starts at all.
- `role.rs`: which of the three roles this process plays (`Host`, `MainWindow`, `CoreService`) and whether it is the window process.
- `window_ipc.rs`: the JSON-lines protocol between host and main-window process, the child's pipe setup, its command loop, the follow-host IP report / configuration / log hooks, and the request/response helper for starting the managed core.
- `window_process.rs`: the host's supervision of the main-window child: starting it with `--main-window`, writing commands, reading its stdout and waiting for its exit on threads, answering its core-start requests, reloading the host configuration (debounced) when the child saved settings, forwarding a moved floating window, and quitting the program when the child is closed and there is no tray.
- `main_window.rs`: the main-window process: window options and remembered size, opening/focusing/showing the report, closing semantics (close the window ends the process; Cmd+Q / Dock quit asks the host to quit the whole program), and the child's `QuitMode::Explicit`.
- `tray.rs`: the menu bar / system tray icon of the host. The Dock icon of a bundled application comes from its `Info.plist`; the runtime setter only covers the bare executable (ADR 0026) and is called by the window process for its own Dock icon. On macOS the host is always an accessory application, so the Dock icon only exists while the main-window process runs. The place of the icon is in physical pixels, so the module also tells the scale of the display the menu bar is on; the panel needs both to put itself under the icon. On macOS the picture of the speed is put straight on the button of the status item as an `NSImage` built from a bitmap of the pixels, each update inside one autorelease pool; the status item, its menu, the clicks and its place still belong to `tray-icon` (`docs/plans/menu-bar-objc-image.md`). It also decides when the speed on the icon is drawn again: not while the screen is off, and not while the two lines on the icon are the ones already there. The floating window decides by the same rule on the same samples, so the two show the same numbers at the same time (`docs/plans/menu-bar-speed-every-second.md`).
- `memory.rs`: gives free memory back to the system after the main window process exits: `mi_collect(true)` for mimalloc and, on macOS, `malloc_zone_pressure_relief` for the malloc zones of the system, once half a second later and once three seconds after that. Since ADR 0049 the window's own memory is released by the child process exiting, so the call returns the host's freed pages (`docs/plans/window-close-memory.md`, `docs/plans/dock-icon-and-memory-relief.md`).
- `screen.rs`: whether the screen is off right now — one question, asked by the modules that draw to the menu bar and the floating window. Drawing a new status item picture costs the system about seven milliseconds however small the picture is, and a picture drawn while the screen is off is never seen; macOS answers with `CGDisplayIsAsleep`, the other systems have no such state and answer "awake". Both the menu bar and the floating window write the change of the answer into the log once, not every sample.
- `panel.rs`: the panel of the menu bar icon, a window of its own. It puts itself centered on the icon, takes the focus of the program (so it is drawn above the other windows), and closes itself when it is not the focused window any more, which is what the user does by clicking somewhere else.
- `floating_window/`: the note on the desktop (the score of the address the machine goes out by and the traffic of the core), a window of its own, so it stays when the main window is minimized or closed. On macOS it is a window of the system (`mac.rs`): a panel drawn out of layers of text, at a level above the Dock (the Dock draws the place of the minimized windows there, which would cover a note that sits in a corner) and below the menu bar, which cannot be minimized at all. Writing a new pair of numbers into a layer costs about a tenth of a millisecond, so the note is written once per sample — once a second. Everywhere else it is a window of the framework (`gpui_window.rs`): a new picture of one of those costs the system several milliseconds whatever is in it, so it is given one at most every two seconds while it is the only thing that writes the traffic, looks once a second whether the system took it away and puts it back if it did; the main window and the panel draw the traffic as a curve and keep a picture every second.
- `build.rs`: embeds the icon of the executable into the binary on Windows only (ADR 0026).
- `scripts/`: the packaging scripts. `build-macos-app.sh` writes `dist/ClashHub.app`, which is the way to run the application without a terminal window (ADR 0026).
- `app.rs`: app-level state, including current route/page, settings, subscription list state, and background task ownership.
- `ui/shell.rs`: top-level layout and shell-region composition.
- `ui/main_menu.rs`: top bar title and the light/dark button, which switches between the two themes of the current color scheme; page navigation belongs to the sidebar.
- `ui/sidebar.rs`: hierarchical page navigation only.
- `ui/workspace.rs`: full-size host for the selected page; no padding or page-specific business logic.
- `pages/mod.rs`: page IDs, titles, and dispatch to page modules.
- `pages/<page>.rs`: page-level presentation. Grow complex pages into `pages/<page>/mod.rs` plus local components/state/tests.
- `pages/components/`: components more than one page uses, e.g. the node card the node page and the node group page share, and the shell of the data tables the connections page and the logs page share (`data_table.rs`): the columns, their order and widths, the sort and the filter. The pages' delegates only draw the cells.
- `pages/policy_groups/`: the 分流策略 page — `groups.rs` (policy groups), `rules.rs` (routing rules), `exits.rs` (exit groups) and `view.rs` (the sankey diagram of the whole policy).
- `features/<feature>/`: reusable business capabilities/use cases that can be used by multiple pages.
- `domain/`: stable business types and rules.
- `infrastructure/`: persistence, filesystem, network, and external integrations.

## Rules

1. Each page has a stable ID, a source module, clear ownership, and tests.
2. Shell regions and pages are different concepts. Never place a whole page implementation in `workspace.rs`.
3. Navigation changes app-level page state; page content is rendered by the page dispatcher.
4. Page-specific logic belongs to the page or a domain/feature module, not in the shell.
5. When a page grows, use a directory: `src/pages/projects/{mod.rs, components/, state.rs, tests.rs}` (or equivalent Rust module layout).
6. Prefer explicit data flow over hidden globals; avoid circular dependencies.
7. Prefer documented GPUI Kit components for common controls.

## The site

`website/` is the site for the people who use the program, not for the people who change it: one page
per screen, with pictures of the program. It is built from the official
[nuxt-ui-templates/docs](https://github.com/nuxt-ui-templates/docs) template, and `.github/workflows/docs.yml`
publishes the newest build to GitHub Pages on every version tag (ADR 0047).

- `website/content/`: the pages, in Chinese, one Markdown file per page; the numbered folders give the
  order of the sidebar.
- `website/app/`: the shell, the header, and `components/content/Shot.vue` — the MDC component a page
  writes as `::shot{name="nodes"}` to put a picture of the program in the text. It joins the address
  itself, because the site is served below `/<repository>/` and a written-out `/shots/x.png` would 404.
- `website/public/shots/`: the pictures. They are taken from a copy of the program pointed at a data
  directory of its own, with a made-up subscription and made-up nodes — never from a real one, because
  the repository is public and a picture stays with the tag it was committed under.
- The site is not part of the four Rust checks: no Rust code builds it, and `pnpm generate` is the only
  thing that has to pass for it. `docs/technology/stack.md` holds the versions and the risks.
