# 技术栈清单

## Rust toolchain

- **Configuration:** repository-root `rust-toolchain.toml`
- **Channel policy:** `stable` until the project validates a specific pinned release against GPUI Kit and its platform requirements
- **Profile/components:** `minimal`, `rustfmt`, `clippy`
- **Ownership:** this file is the single source of truth for the channel and components; do not duplicate a conflicting version elsewhere
- **Change validation:** record the reason and compatibility evidence, then run `rustc --version`, `cargo check`, `cargo fmt --check`, and `cargo clippy --all-targets --all-features -- -D warnings` where supported

本文件是项目当前采用技术的事实清单。技术升级后，应更新本文件，不要仅依赖 `Cargo.toml` 推断用途和架构约束。

## 开发工具与门禁

### GitHub Actions（CI）

- **名称与用途：** `.github/workflows/ci.yml` 跑项目的四道门禁 ✓（格式化 ✓、编译 ✓、测试 ✓、静态检查 ✓）。
- **采用状态：** 已采用 ✓。
- **版本策略：** 工作流固定在 `actions/checkout@v5` ✓、`dtolnay/rust-toolchain@master` ✓、
  `Swatinem/rust-cache@v2` ✓；Rust 的通道与组件由根目录的 `rust-toolchain.toml` 决定 ✓。
- **覆盖范围：** `push` 与 `pull_request` 都对 `main` 与 `dev` 触发 ✓；
  门禁在**五个平台**上各跑一遍 ✓：`macos-latest` ✓、`macos-26` ✓、`macos-15` ✓、`windows-latest` ✓、
  `windows-11-arm` ✓（矩阵并行 ✓，`fail-fast` 关掉 ✓）。列多个 macOS 镜像还有第二个用处：
  每个镜像是自己的机器池 ✓，2026-12-14 那天最新那个连续两小时没机器 ✓，别的池子还能进 ✓。
- **采用理由：** 程序在 macOS 与 Windows 上都跑 ✓，跟系统说话的那部分代码在 `cfg` 后面 ✓，
  只在一个平台上编译过就等于另一半没人检查 ✓。
- **未选替代方案：** 只在 macOS 上跑 ✓（Windows 的代码一直没有反馈 ✓）；
  拆成两个工作流文件 ✓（内容重复 ✓）。
- **官方文档：** https://docs.github.com/actions
- **验证命令：** 推送 `dev` 之后看五个矩阵作业的结果 ✓；本地先跑 `scripts/check.ps1` ✓
  （它按主机架构选 MSVC 环境 ✓：x64 用 `vcvars64.bat` ✓，ARM64 用 `vcvarsarm64.bat` ✓）。
- **风险：** Windows 的 runner 跑在会话 0 里 ✓，页面测试要开窗 ✓ → 真跑不通时把 `cargo test`
  挪回 macOS ✓，Windows 只留 `check` 与 `clippy` ✓。
- **回退：** 把 `matrix` 去掉 ✓、把 `dev` 从 `branches` 里去掉 ✓。

### 门禁脚本

- **名称与用途：** `scripts/check.ps1`（Windows ✓）与 `scripts/check.sh`（macOS/Linux ✓）
  是四道门禁的**唯一入口** ✓：依次跑 ✓、各自打印退出码 ✓、有一道没过就以非零码退出 ✓。
- **采用状态：** 已采用 ✓；CI 跑的就是这两个脚本 ✓（本地与 CI 永远一致 ✓）。
- **版本策略：** 只用 PowerShell 与 bash 自带的东西 ✓，不装新的依赖 ✓。
- **适用模块：** 只有仓库根目录 ✓；不碰产品代码 ✓。
- **采用理由：** 四道门禁每次都要手拼「先调 `vcvars64.bat` ✓，再逐条跑 cargo ✓」的长命令 ✓。
- **未选替代方案：** `cargo xtask` ✓（要多一个 crate ✓）；justfile ✓（多一个工具 ✓）；
  只在 CI 里写四条 cargo ✓（本地与 CI 会慢慢不一样 ✓）。
- **验证命令：** `pwsh -NoProfile -File scripts\check.ps1` ✓；`bash scripts/check.sh` ✓。
- **风险：** 找 `vcvars64.bat` 的方式会过时 ✓ → 先问 `vswhere.exe` ✓ 再扫常见目录 ✓，
  找不到就明说 ✓，不猜 ✓。
- **回退：** 删掉两个脚本 ✓，CI 改回直接写四条 cargo ✓。

### 隔离验证工具

- **名称与用途：** `scripts/verify/` 下的三个脚本 ✓：`prepare-appdata.ps1`（隔离的数据目录 ✓）、
  `fake-core.ps1`（假内核 ✓）、`capture.ps1`（截图 ✓、点击 ✓、滚轮 ✓）。
- **采用状态：** 已采用 ✓；只在手工验证时用 ✓，**不进 CI** ✓。
- **版本策略：** 只用 PowerShell 与系统自带的 sqlite3 ✓；不新增依赖 ✓。
- **适用模块：** 只有仓库根目录 ✓。
- **采用理由：** 这些脚本原来放在 `target/` 下 ✓，一次清理就没了 ✓（本轮丢过两轮 ✓）。
- **未选替代方案：** 写成 Rust 的集成测试 ✓（要驱动真的窗口 ✓，会把「手工看一眼」塞进 CI ✓，慢且脆 ✓）。
- **官方文档：** 用法写在 `scripts/verify/README.md` ✓。
- **验证命令：** `pwsh -NoProfile -File scripts\verify\prepare-appdata.ps1` ✓、
  `pwsh -NoProfile -File scripts\verify\fake-core.ps1` ✓、
  `pwsh -NoProfile -File scripts\verify\capture.ps1 -Action list` ✓。
- **风险：** 假内核只过 TCP ✓，程序走的是本地套接字 ✓（ADR 0036 ✓）→ 副本的 `runtime.yaml`
  里要去掉本地套接字 ✓、改用 `external-controller` ✓；程序改了设置会重写那个文件 ✓ →
  重跑一次 `prepare-appdata.ps1` 即可 ✓。
- **回退：** 删掉 `scripts/verify/` ✓，产品代码不受影响 ✓。

### 文档站（website/）

- **名称与用途：** `website/` 是给使用者看的中文介绍站 ✓（功能页 ✓、截图 ✓、常见问题 ✓），
  由 `.github/workflows/docs.yml` 在发版时构建成静态文件 ✓ 并发到 GitHub Pages ✓。
- **采用状态：** 已采用 ✓（2026-12-14，ADR 0047）✓；只在 `website/` 与那个工作流里用 ✓，
  **不进 Rust 的四道门禁** ✓。
- **版本策略：** Node 固定 **22（LTS）** ✓（工作流里写死 ✓）；pnpm 由 `website/package.json` 的
  `packageManager` 决定 ✓；Nuxt / Nuxt UI / Nuxt Content 用 `^` 的范围 ✓ +
  `pnpm-lock.yaml` 锁死 ✓，CI 用 `--frozen-lockfile` ✓（锁文件与 `package.json` 不一致就失败 ✓）。
- **适用模块：** 只有 `website/` ✓、`.github/workflows/docs.yml` ✓、
  `.github/workflows/build.yml` 里那一步「按名字叫 docs」✓。
- **采用理由：** 要求就是用官方 `nuxt-ui-templates/docs` 模板 ✓；它自带侧栏 ✓、目录 ✓、
  搜索 ✓、明暗 ✓，内容是一堆 Markdown ✓，写中文不用碰组件 ✓。
- **未选替代方案：** VitePress ✓（要另起一套主题 ✓）；手写静态 HTML ✓（侧栏与搜索自己写 ✓）；
  每个 tag 一份站点 ✓（产物越攒越多 ✓，见 ADR 0047）✓。
- **官方文档：** https://nuxt.com/templates/nuxt-ui-docs ✓、https://ui.nuxt.com/ ✓、
  https://content.nuxt.com/ ✓、https://docs.github.com/pages ✓。
- **验证命令：** `cd website` → `pnpm install --frozen-lockfile` →
  `$env:NUXT_APP_BASE_URL='/clashhub/'; pnpm generate` ✓（产物 `.output/public` ✓）；
  本机预览用它自己的 `.tools/shots/serve-site.js` ✓（按 `/clashhub/` 前缀挂出来 ✓）。
- **风险：** ① `@nuxt/content` v3 的构建期依赖 `better-sqlite3` 是原生模块 ✓ ——
  Node 22 与 26 都有预编译包 ✓，其他版本可能要现编 ✓；
  ② 构建要联网取 Public Sans（`@nuxt/fonts` ✓，取一次打进产物 ✓）；
  ③ 依赖树很大（约 800 个包 ✓）→ 只放在 `website/node_modules` ✓、已进 `.gitignore` ✓；
  ④ Pages 要在仓库设置里手动选一次 **GitHub Actions** ✓，否则工作流失败在 `configure-pages` ✓。
- **回退：** 删掉 `website/` ✓ 与 `.github/workflows/docs.yml` ✓、
  去掉 `.gitignore` 里那几行 ✓、删掉本节与 ADR 0047 ✓；Rust 侧零改动 ✓。

## 当前技术

| 技术 | 状态 | 版本/策略 | 用途 | 使用边界 | 官方文档 |
|---|---|---|---|---|---|
| Node.js（站点构建） | 已采用（2026-12-14，ADR 0047） | 固定 `22`（LTS）；只在 `website/` 与 `docs.yml` 里用 | 构建文档站：`pnpm generate` 产出静态文件 | `website/` 与 `.github/workflows/docs.yml`；不进 Rust 门禁 | https://nodejs.org/ |
| pnpm（站点构建） | 已采用（2026-12-14，ADR 0047） | 版本由 `website/package.json` 的 `packageManager` 定；`pnpm-lock.yaml` 入库 | 装依赖与跑 npm 脚本；CI 用 `--frozen-lockfile` | 同左 | https://pnpm.io/ |
| Nuxt / Nuxt UI / Nuxt Content（文档站） | 已采用（2026-12-14，ADR 0047） | Nuxt 4、Nuxt UI 4、Nuxt Content 3（`^` 范围 + 锁文件） | 文档站的框架、组件与 Markdown 内容集合 | `website/`；模板来自 nuxt-ui-templates/docs（MIT） | https://ui.nuxt.com/、https://content.nuxt.com/ |
| Rust | 已采用 | Stable toolchain；具体版本由团队/CI 统一 | 应用语言、类型系统和构建 | 应用与业务模块 | https://www.rust-lang.org/ |
| Cargo | 已采用 | 随 Rust 工具链 | 依赖管理、构建、测试 | 仓库构建入口 | https://doc.rust-lang.org/cargo/ |
| GPUI Kit | 已采用 | `1.1.0`（2026-12-21 由 1.0.0 升级 ✓，ADR 0051 ✓；1.0.0 于 2026-12-15 采用 ✓，ADR 0048 ✓；以 `Cargo.toml` 的版本约束为准 ✓）；升级前核对变更 ✓ | 桌面 UI、组件、Icon 和资源重导出 | `src/ui/`、`src/pages/` 等 UI 层 | https://gpui-kit.com/、https://gpui-kit.com/llms-full.txt |
| GPUI Fast（界面引擎） | 已采用（2026-12-08，ADR 0041） | `gpui-kit` 的 `gpui-fast` 特性（gpui-fast 0.1.24、gpui-fast-platform 0.1.24、Windows 上 gpui-fast-windows 0.1.24）；正常依赖与开发依赖都关掉默认特性并显式启用，锁文件里各只有一份 | 界面运行时：渲染、布局、事件与调度 | 由 `gpui-kit` 重导出，程序代码只用 `gpui_kit::*`，不直接引用 `gpui_fast` | https://github.com/longbridge/gpui-fast |
| futures | 已采用（2026-12-10） | `0.3`（实际 0.3.34；已在锁文件里，随框架带入，没有新增 crate） | 无阻塞通道：托盘事件、系统代理变更通知把后台线程的信号交给程序，程序不用轮询 | `src/tray.rs`、`src/features/system_proxy/` | https://docs.rs/futures/ |
| mimalloc | 已采用（2026-12-08，ADR 0041） | `0.1`（实际 0.1.52）；默认特性 | 全局分配器：程序每帧大量分配和释放小对象 | `src/main.rs` 的 `#[global_allocator]`；`src/memory.rs` 在主窗口关闭时调 `mi_collect(true)` 把空闲页还给系统，并在 macOS 上同时调系统 libc 的 `malloc_zone_pressure_relief(null, 0)` 归还可回收页（系统调用，不是新依赖，`docs/plans/dock-icon-and-memory-relief.md`）；业务模块不感知 | https://docs.rs/mimalloc/ |
| GPUI Kit `profiler` 特性 | 已采用 | 随 GPUI Kit 1.1.0；打开 `gpui?/profiler`（带来传递依赖 `hdrhistogram`） | 卡死监视器（`App::start_hang_monitor`）与帧的阶段计时，用来查「窗口不响应」（ADR 0040） | `src/main.rs`、`src/timed.rs`；只做诊断，不参与功能 | https://docs.rs/gpui-kit/ |
| GPUI Kit Assets（Lucide 图标） | 已采用（经 GPUI Kit 重导出） | 与 GPUI Kit 同版本（当前 1.1.0），同升同退 | Lucide SVG 图标资源，按需注册额外图标 | `src/main.rs` 资源组合、UI 的 `Icon`/`IconName` | https://docs.rs/gpui-kit-assets/、https://lucide.dev/ |
| serde_yaml | 已采用 | `0.9`；实际版本见 lockfile，升级前复核维护状态 | 默认、自定义、订阅及运行时 YAML 树与序列化 | `src/features/config_support/`、`src/features/application_config/`、`src/features/mihomo_config/`、`src/features/subscription_manager/` | https://docs.rs/serde_yaml/ |
| reqwest | 已采用 | 精确版本见 `Cargo.toml`；仅在有明确网络需求时升级 | HTTP 客户端，用于下载 mihomo 核心 | `src/features/core_manager/`、`src/infrastructure/` | https://docs.rs/reqwest/ |
| ring（直接依赖，与 rustls 共用同一实例） | 已采用（2026-12-14） | `ring 0.17`；本来就在树里（rustls 的 TLS 握手用它），写进 `Cargo.toml` 只是为了让 `ring::digest` 能直接引用，不多编译一份 | 算 SHA-256：程序自更新时把下载回来的安装包和发布页给的 `digest` 对一下 | 仅 `src/features/app_update/install.rs`；不得用来做别处的加密 | https://docs.rs/ring/ |
| rustls 与 rustls-native-certs | 已采用（直接依赖，与 reqwest 共用同一实例） | `rustls 0.23`（ring 提供者，默认特性关闭）、`rustls-native-certs 0.8`；版本随 reqwest 的 rustls-tls 特性走 | 自己量线路的往返时间：连上代理、和站点做完 TLS 握手（ADR 0032） | 仅 `src/features/handshake/`；其余模块不得直接用 rustls | https://docs.rs/rustls/、https://docs.rs/rustls-native-certs/ |
| serde / serde_json | 已采用 | 精确版本见 `Cargo.toml` | GitHub Release API JSON 解析 | `src/features/core_manager/`、`src/domain/` | https://serde.rs/ |
| flate2 | 已采用 | 精确版本见 `Cargo.toml` | 解压 mihomo `.gz` 包 | `src/features/core_manager/` | https://docs.rs/flate2/ |
| zip | 已采用 | 精确版本见 `Cargo.toml` | 解压 mihomo Windows `.zip` 包 | `src/features/core_manager/` | https://docs.rs/zip/ |
| rusqlite | 已采用 | `0.32`，启用 `bundled`；升级前核对 SQLite 版本 | 订阅设置的嵌入式 SQLite 持久化 | 仅 `src/features/subscription_manager/` | https://docs.rs/rusqlite/ |
| base64 | 已采用 | 精确版本见 `Cargo.toml` | 解码 Base64 编码的订阅配置与国旗的 data URI | `src/features/subscription_manager/`、`src/features/flags/` | https://docs.rs/base64/ |
| rs-grid-icons | 已采用 | `0.1`；精确版本见 lockfile，升级前复核上游来源 | 内嵌 254 面国旗的 SVG（源自 lipis/flag-icons v7.5.0，MIT）；emoji 的国旗在有的系统上画不出来（macOS 没有台湾的旗帜） | 仅 `src/features/flags/`；其余模块不得直接引用 | https://docs.rs/rs-grid-icons/、https://github.com/lipis/flag-icons |
| gpui-component | 已采用（经 GPUI Kit 重导出，不再直接依赖 ✓） | 与 GPUI Kit 同版本（当前 1.1.0 ✓）；锁文件里只有一个实例 ✓ | 组件：按钮 ✓、表单 ✓、表格 ✓、差异视图 ✓ 等 | 全部经 `gpui_kit::component::` 使用 ✓；项目代码不直接引用 `gpui_component::` ✓ | https://docs.rs/gpui-component/ |
| tree-sitter 与 tree-sitter-yaml | 已移除 ✓（ADR 0034 ✓） | 不再进依赖树 ✓ | 原为内置代码编辑器的 YAML 高亮与折叠 ✓，那个编辑器已经没有了 ✓ | 项目代码不调用 tree-sitter API ✓ | https://tree-sitter.github.io/tree-sitter/ |
| objc2、objc2-foundation、objc2-app-kit 与 objc2-quartz-core | 已采用（仅 macOS 目标） | `objc2 0.6`、`objc2-foundation 0.3`、`objc2-app-kit 0.3`、`objc2-quartz-core 0.3`（只开 `CALayer` 与 `CATextLayer` 两个特性）；以 lockfile 为准 | 菜单栏：运行时设置 Dock 图标（`-[NSApplication setApplicationIconImage:]`）、读取 `NSData`、问屏幕缩放（`-[NSScreen backingScaleFactor]`，托盘图标的位置是物理像素，要换算成点）；菜单栏测速图标：把 RGBA 像素装进 `NSBitmapImageRep` 与 `NSImage` 直接设到 `NSStatusItem` 的按钮上（`-[NSButton setImage:]`），每次更新在 `objc2::rc::autoreleasepool` 里（`docs/plans/menu-bar-objc-image.md`）；浮窗：`NSPanel` 与图层（设计 `docs/designs/native-floating-window.md`，每次更新约 0.12 毫秒） | 仅 `src/tray.rs` 与 `src/floating_window/mac.rs`；其余模块不得直接调用 Objective-C 运行时 | https://docs.rs/objc2/、https://docs.rs/objc2-app-kit/、https://docs.rs/objc2-quartz-core/ |
| tray-icon | 已采用 | `0.26`，关闭默认特性（无 libappindicator） | 菜单栏（macOS）/ 系统托盘（Windows）图标与菜单；macOS 上仍由它持有状态栏项、菜单、左右键转发、工具提示与位置，测速图标换图改由 `set_menu_bar_picture` 直接设按钮的 `NSImage`，并在换图后同步它加在按钮上的点击子视图的帧（`docs/plans/menu-bar-objc-image.md`） | 仅 `src/tray.rs` | https://docs.rs/tray-icon/ |
| fancy-regex | 已采用 | `0.20.0`；以 lockfile 为准 ✓ | 出口分组的正则条件 ✓（支持前后查找 ✓，ADR 0035 ✓） | 仅 `src/features/node_groups/` ✓；项目代码不直接写正则 ✓ | https://docs.rs/fancy-regex/ |
| log | 已采用 | `0.4`；实际版本见 lockfile | 日志的门面：程序用 `log::info!` 一类的宏写日志，由 `features/logging` 里的 logger 写进轮转的日志文件 | 仅 `src/features/logging/` 放 logger；其余模块只调 `features::logging` 的 `info/warn/error` | https://docs.rs/log/ |
| image | 已采用 | `0.25`，仅 `png` 特性 | 解码应用图标（PNG）与托盘图标的像素 | 仅 `src/tray.rs` | https://docs.rs/image/ |
| winres | 已采用（仅 Windows 目标，构建期） | `0.1` | 把 `src/icon/windows/CatHead-color.ico` 嵌进可执行文件的资源 | 仅 `build.rs`（`cfg(windows)` 分支） | https://docs.rs/winres/ |
| Rust 测试工具链 | 已采用 | 随 Rust 工具链及所选测试依赖 | 单元测试、集成测试与质量门禁 | `src/` 与 `tests/` | https://doc.rust-lang.org/book/ch11-00-testing.html |
| GPUI Kit 测试支持 | 已采用（仅开发依赖） | `gpui-kit` 的 `test-support` 特性 ✓（`[dev-dependencies]` ✓，与正式依赖同版本 ✓） | 在无屏幕的窗口里画出程序 ✓ 并模拟点击 ✓，页面层的测试靠它 ✓ | 仅 `src/pages/render_tests.rs` ✓；正式构建 ✓ 不带这个特性 ✓ | https://docs.rs/gpui-kit/ |

> 上表记录的是项目设计约定，不代表已在所有操作系统完成验证。依赖的实际解析版本以 lockfile 和构建结果为准。

### GPUI Kit 1.1.0

- **状态：** 已采用（2026-12-21 升级 ✓，ADR 0051 ✓；见 `docs/plans/shared-latency-kit-110.md` ✓、`docs/designs/shared-latency-kit-110.md` ✓；1.0.0 见下一节与 ADR 0048 ✓）。
- **版本策略：** `gpui-kit = "1.1.0"` ✓（开发依赖同版本 ✓，特性列表不变 ✓：`gpui-fast` ✓、`component` ✓、`assets` ✓、`x11` ✓、`web-threads` ✓、`profiler` ✓；开发依赖多 `test-support` ✓）；`gpui-base` ✓、`gpui-component` ✓、`gpui-component-macros` ✓、`gpui-kit-assets` ✓ 同为 1.1.0 ✓，锁文件里各只有一份 ✓。
- **底层：** GPUI Fast 0.1.24（`gpui-fast-platform` 0.1.24 ✓、`gpui-fast-windows` 0.1.24 ✓）；`gpui-fast-windows 0.1.24` 的 VSync 线程循环已原生「先取走帧请求、不可呈现时丢弃并清 `frame_signal`」 ✓，ADR 0050 的 0.1.23 本地补丁与 `vendor/gpui-fast-windows/` 已退役 ✓，根 `Cargo.toml` 不再有 `[patch.crates-io]` ✓。
- **图标资源：** 1.1.0 的默认组件图标包不含 `icons/gauge.svg`，面板测速按钮用的 `IconName::Gauge` 已加入 `src/main.rs` 的 `icon_assets!(ExtraIcons, [...])` 手工嵌入 ✓；`every_icon_the_program_uses_can_be_loaded` 覆盖 ✓。
- **兼容性：** 对 1.0.0 的公开 API 无破坏性变更，项目代码除上述图标嵌入外无需改动即编译通过 ✓。
- **验证命令：** `scripts/check.ps1` ✓（四项退出码 0 ✓，932 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓）；`cargo tree -i gpui-kit` ✓、`cargo tree -i gpui-fast-windows` ✓、`cargo tree -i gpui-kit-assets` ✓ 各只有一份正确版本 ✓。
- **风险与约束：** 只在本机 Windows 验证了编译、测试与门禁 ✓；macOS 由 CI 五平台确认；本机无法截屏复验界面 ✓。
- **回退策略：** 两处 `gpui-kit` 改回 `"1.0.0"` 并 `cargo update -p gpui-kit --precise 1.0.0` ✓，恢复 `vendor/gpui-fast-windows/` 与 `[patch.crates-io]`（ADR 0050）✓；没有数据迁移 ✓。
- **关联文档：** `docs/decisions/0051-gpui-kit-1-1-0.md` ✓、`docs/decisions/0050-vendor-gpui-fast-windows-frame-schedule.md` ✓。

### GPUI Kit 1.0.0（历史）

- **状态：** 曾采用（2026-12-14 发布的 1.0.0 ✓，第一个稳定版 ✓，见 `docs/plans/gpui-kit-1-0.md` ✓、ADR 0048 ✓；2026-12-21 升到 1.1.0 ✓）。
- **版本策略：** `gpui-kit = "1.0.0"` ✓（开发依赖同版本 ✓，特性列表不变 ✓：`gpui-fast` ✓、`component` ✓、
  `assets` ✓、`x11` ✓、`web-threads` ✓、`profiler` ✓；开发依赖多 `test-support` ✓）；
  `gpui-component` ✓、`gpui-base` ✓、`gpui-component-macros` ✓、`gpui-kit-assets` ✓ 与它同版本 ✓，
  锁文件里各只有一份 ✓。
- **底层：** GPUI Fast 0.1.23（`gpui-fast-platform` 0.1.23 ✓）；项目用 `gpui-fast` 特性 ✓，
  `cargo tree -i gpui-pre` 应当找不到 ✓、`cargo tree -i gpui` 应当无输出 ✓（1.0 的默认后端改成官方
  GPUI 0.3.0 ✓，`gpui-pre` 特性名保留 ✓；项目不开它 ✓，锁文件里仍有它的解析条目 ✓）。
- **本地补丁（2026-12-17，ADR 0050）：** `gpui-fast-windows 0.1.23` 的按需帧调度在窗口创建时（显示前）被 VSync 线程观察到不可呈现就跳过，却没有取走帧请求，`pending` 永久停在 true，之后所有帧请求都不再唤醒线程，主窗口点击后画面不刷新（要最小化再恢复才更新）✓。crates.io 上 `gpui-fast-windows` 最新仍是 0.1.23 ✓；仓库 `vendor/gpui-fast-windows/` 保存 0.1.23 源码 ✓，只改 `src/platform.rs` VSync 线程循环先 `take_request` 再判断 `presentable` ✓，根 `Cargo.toml` 用 `[patch.crates-io]` 指向该路径 ✓；版本仍为 0.1.23 ✓、依赖约束与特性不变 ✓、没有新增 crate ✓。升级 `gpui-kit` 时核对上游是否已修，修了就去掉 patch 与 vendor 目录 ✓（2026-12-21：`gpui-kit 1.1.0` 带来的 `gpui-fast-windows 0.1.24` 已含同一修复 ✓，patch 与 vendor 目录已退役 ✓，见 ADR 0051 ✓）。
- **用上的新东西：** 无 —— **业务代码一行未改** ✓（1.0.0 的破坏性改动项目都没用到 ✓，逐条核对见计划文档 ✓）。
- **破坏性改动与项目的关系：** `IconName` 变 `#[non_exhaustive]` ✓、`Colorize::mix` 权重修正 ✓、
  `Sheet::title` 要 `'static` ✓、GPUI Shell `set_props` 回滚 ✓ —— 项目都没用到或编译通过 ✓；
  行为变化（只读/禁用输入框清撤销历史 ✓、单行输入框粘多行折成空格 ✓、键盘移焦只滚到露出焦点 ✓、
  `SidebarMenu::children` 改追加 ✓、TextView 行内图片贴基线 ✓）不改代码 ✓，`children` 每项只调一次 ✓；
  **Windows 清单**：1.0.0 的 `gpui-fast` 特性不再开 `windows-manifest-provided-by-host` ✓，只用 GPUI Fast
  的应用由 GPUI Fast 自己嵌清单 ✓ → `build.rs` 不再嵌 `app.manifest.xml` ✓（与 GPUI Fast 自带的逐字节
  一致 ✓）、删掉那份文件 ✓；两边都嵌会在链接时报重复 MANIFEST 资源 ✓。
- **验证命令：** `scripts/check.sh` ✓、`scripts/build-macos-app.sh` ✓、`cargo tree -i gpui-kit` ✓、
  `cargo tree -i gpui-component` ✓、`cargo tree -i gpui-pre`（应当找不到 ✓）、`cargo tree -i gpui`
  （应当无输出 ✓）。
- **风险与约束：** 组件行为变化要靠页面渲染测试与手动看页面 ✓（本机没有截屏权限，目视未运行 ✓）；
  Windows 构建本机不能交叉编译 ✓，由 CI 五平台确认 ✓；本机 stable 1.100.1 编译通过 ✓；许可证仍是
  Apache-2.0 ✓。
- **回退策略：** 两处版本约束改回 `0.13.0` 并 `cargo update -p gpui-kit --precise 0.13.0` ✓，
  `build.rs` 与 `src/icon/windows/app.manifest.xml` 恢复原样 ✓；没有数据迁移 ✓。
- **关联文档：** `docs/plans/gpui-kit-1-0.md` ✓、`docs/designs/gpui-kit-1-0.md` ✓、
  `docs/decisions/0048-gpui-kit-1-0-0.md` ✓。

### GPUI Kit 0.13.0（历史）

- **状态：** 曾采用（2026-12-07 发布的 0.13.0 ✓，见 `docs/plans/gpui-kit-0-13.md` ✓），2026-12-15 升到 1.0.0。
- **版本策略：** `gpui-kit = "0.13.0"` ✓（开发依赖同版本 ✓）；`gpui-component` ✓、
  `gpui-base` ✓、`gpui-kit-assets` ✓ 与它同版本 ✓（经 `gpui-kit` 重导出 ✓），锁文件里各只有一份 ✓。
- **底层：** gpui-pre 0.3.16、GPUI Fast 0.1.22（`gpui-fast-platform` 0.1.22 ✓）；项目用 `gpui-fast`
  特性，`cargo tree -i gpui-pre` 应当找不到 ✓。
- **最低 Rust：** 1.100（本机 stable 1.100.1 ✓）。
- **破坏性改动与项目的关系：**
  - `open_window` 异步（返回 `Task`，构造器要 `'static`，丢弃任务会取消开窗）：`src/tray.rs`（主窗口）、
    `src/panel.rs`（菜单栏面板）、`src/pages/render_tests.rs`（页面测试）三处改成等任务；主窗口与面板
    各多一个「正在打开」的标记，挡住重复开窗 ✓。
  - `open_dialog` / `open_alert_dialog` 返回 `DialogId`：项目的调用都是语句形式，一处不用改 ✓。
  - tree-sitter 0.27、`TextMark` / `BlockNode::Root` 的新字段、`gpui_shell::ComponentWindowOpener`：
    项目用不到 ✓。
  - 布局引擎换版本（taffy 0.15 → 0.16）：百分比高度遇到「高度由内容决定」的父元素时不再回退到窗口
    高度。应用的根元素补了 `size_full()`，否则外壳高度塌掉、左侧导航占着宽度却没有高度（2026-12-09
    修复，回归测试 `the_sidebar_lists_the_pages` ✓）。
- **验证命令：** `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`、`cargo tree -i tree-sitter`（应当找不到 ✓）、
  `cargo tree -i gpui-pre`（应当找不到 ✓）。
- **风险与约束：** GPUI Fast 下菜单、弹层、下拉与提示可以超出窗口；小版本会改组件行为（表格 ✓、标签页 ✓、
  菜单 ✓、弹窗 ✓、滚动条 ✓），要看一眼主要页面；这个环境没有显示器，手动验证未运行。
- **回退策略：** 版本约束改回 `0.12.0` 并 `cargo update -p gpui-kit --precise 0.12.0`，同时还原三处
  开窗的改动；没有数据迁移 ✓。
- **关联文档：** `docs/plans/gpui-kit-0-13.md`、`docs/designs/gpui-kit-0-13.md`。

### GPUI Kit 0.12.0（历史）

- **状态：** 曾采用（2026-11-30 发布的 0.12.0 ✓，见 `docs/plans/gpui-kit-0-12.md` ✓），2026-12-09 升到 0.13.0。
- **版本策略：** `gpui-kit = "0.12.0"` ✓（开发依赖同版本 ✓）；`gpui-component` ✓、
  `gpui-base` ✓、`gpui-kit-assets` ✓ 与它同版本 ✓（经 `gpui-kit` 重导出 ✓），锁文件里各只有一份 ✓。
- **底层：** 2026-12-08 起用 `gpui-fast` 特性（gpui-fast 0.1.20、gpui-fast-platform 0.1.20，ADR 0041 ✓）；`gpui-pre` 不再进依赖树（`cargo tree -i gpui-pre` 应当找不到 ✓）。
- **宿主清单：** gpui-kit 给 gpui-fast 开了 `windows-manifest-provided-by-host`，所以 `build.rs` 嵌 `src/icon/windows/app.manifest.xml`（通用控件 6.0、PerMonitorV2、SegmentHeap）。没有它，程序在启动前报「无法定位程序输入点 TaskDialogIndirect」✓。
- **破坏性改动与项目的关系：** `gpui-pre` 变成默认特性（项目用默认特性 ✓）；新增默认特性
  `web-threads`（只影响 wasm ✓）；WebView 换成上游 Wry（项目不用 `gpui-webview` ✓）；
  `PopupMenuItem` 变体加字段（项目只用 `PopupMenuItem::new`、`separator()` 构造器 ✓）；
  `InputMode::Extras` 变成 `TextareaExtras`（项目没用到 ✓）。代码一行没改 ✓。
- **验证命令：** `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`、`cargo tree -i tree-sitter`（应当找不到 ✓）。
- **风险与约束：** 小版本会改组件的行为（表格 ✓、标签页 ✓、菜单 ✓、弹窗 ✓、滚动条 ✓），
  要看一眼主要页面；这个环境没有显示器，手动验证未运行。
- **回退策略：** 版本约束改回 `0.11.0` 并 `cargo update -p gpui-kit --precise 0.11.0`；没有数据迁移 ✓。
- **关联文档：** `docs/plans/gpui-kit-0-12.md`、`docs/designs/gpui-kit-0-12.md`。

### GPUI Kit 0.11.0（历史）

- **状态：** 曾采用（2026-11-23 发布的 0.11.0 ✓，见 `docs/plans/gpui-kit-0-11.md` ✓），2026-12-06 升到 0.12.0。
- **版本策略：** `gpui-kit = "0.11.0"` ✓（开发依赖同版本 ✓）；`gpui-component` ✓ 与它同版本 ✓
  （经 `gpui-kit` 重导出 ✓，ADR 0034 ✓），锁文件里各只有一个实例 ✓。
- **用上的新东西：** 输入框下面挂候选列表（`Input::list` ✓）——规则编辑器的「匹配内容」下面挂着
  机器上已有的规则集名字 ✓，选中就填进去 ✓。
- **破坏性改动：** Linux 的 X11 变成默认特性 ✓（项目用默认特性 ✓）；日历 ✓、日期选择器 ✓、
  时间输入框 ✓ 改用 `jiff` ✓（项目不用这些组件 ✓）；GPUI 给每个 `Element` 加了通用的
  `IntoElement` ✓ → 项目自己的 `FlipCard` ✓ 那份删掉 ✓；`Path` ✓ 不再是泛型 ✓、
  `WindowBounds::centered` ✓ 改了参数 ✓、`FillOptions::tolerance` ✓ 没了 ✓（项目都没用到 ✓）。
- **验证命令：** `cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets
  --all-features -- -D warnings`、`cargo tree -i gpui-kit -d`、`cargo tree -i gpui-component
  -d`、`cargo tree -i tree-sitter`（应当找不到 ✓）；运行应用看主要页面 ✓。
- **风险与约束：** 小版本会改组件的行为（表格 ✓、标签页 ✓、菜单 ✓、滚动条 ✓、弹窗 ✓），所以要
  看一眼主要页面 ✓；依赖树里 `gpui-pre` ✓ 也升了（0.3.12 → 0.3.14 ✓）。
- **回退策略：** 版本约束改回 `0.10.0` 并 `cargo update` ✓，把 `FlipCard` ✓ 那份
  `IntoElement` ✓ 改回来 ✓，去掉候选列表 ✓；没有数据迁移 ✓。
- **关联文档：** `docs/plans/gpui-kit-0-11.md`、`docs/designs/gpui-kit-0-11.md`。

### GPUI Kit 0.10.0（历史）

- **状态：** 曾经采用 ✓（2026-11-16 发布的 0.10.0 ✓，见 `docs/plans/gpui-kit-0-10.md` ✓），
  2026-11-25 升到 0.11.0 ✓。
- **用上的新东西：** 可搜索的下拉框把匹配的字高亮（`Combobox::highlight_matches` ✓）；忙着
  的按钮转圈（`Button::loading` ✓）；表格的滚动条一直看得见（`DataTable::scrollbar_mode` ✓）。
- **关联文档：** `docs/plans/gpui-kit-0-10.md`、`docs/designs/gpui-kit-0-10.md`。

### GPUI Kit Assets（Lucide 图标）

- **状态：** 已采用，通过 `gpui_kit::assets` 和 `gpui_kit::component::Icon` 使用，不直接引用 assets crate。
- **用途：** 为颜色模式切换、导航和配置操作提供 Lucide SVG 图标。
- **版本策略：** 与 GPUI Kit 同版本（当前 0.8.1，内置 Lucide 1.43.0）；升级 GPUI Kit 时同步验证。
- **使用范围：** `src/main.rs` 的 `AppAssets` 资源组合及 UI 图标的声明。
- **禁止范围：** 业务/功能模块不得直接依赖图标资源；不得改用 `AllAssets` 嵌入完整图标目录。
- **选择理由：** 统一 `IconName` 与资源加载接口，避免应用绕过 GPUI Kit facade；`icon_assets!` 宏可按需只编译额外 SVG。
- **替代方案：** `lucide-gpui` 会引入另一套 GPUI 类型，不采用；直接依赖 `gpui-kit-assets` 已无必要（见 `docs/decisions/0005-theme-and-lucide-assets.md`）。
- **官方文档：** https://gpui-kit.com/component/icon/、https://docs.rs/gpui-kit-assets/、https://lucide.dev/
- **依赖入口：** `Cargo.toml` 仅声明 `gpui-kit`；`src/main.rs` 使用 `gpui_kit::assets::icon_assets!(ExtraIcons, [Sun, Moon])`。
- **验证命令：** `cargo check`、`cargo test`、`cargo build`；额外图标未注册时按钮空白，可通过运行应用目视确认。
- **风险与约束：** 图标 ID 写错会在编译期报错；运行时资源缺失表现为空白图标；许可证为 Apache-2.0（crate）/ ISC（Lucide SVG），随依赖保留声明。
- **升级与回退：** 随 GPUI Kit 升级并检查图标变体；回退时可恢复直接 assets 依赖，但需保持版本一致。
- **关联文档：** `docs/decisions/0005-theme-and-lucide-assets.md`、`docs/plans/gpui-kit-mihomo-persistence.md`。

### serde_yaml

- **状态：** 已采用；上游 0.9 标记 deprecated，后续升级必须复核维护状态。
- **用途：** 解析默认 YAML、`settings.yaml` 和 `application.yaml`，生成字段元数据，计算稀疏覆盖、深合并、空值清理及运行时 YAML。
- **版本策略：** `serde_yaml = "0.9"`，实际锁定为 `0.9.34+deprecated`；与现有 serde 技术栈保持一致。
- **使用范围：** `src/features/config_support/`、`src/features/application_config/`、`src/features/mihomo_config/`、`src/features/subscription_manager/`；页面通过对应功能接口访问，不直接操作 YAML Value。
- **选择理由：** 完整支持 YAML 类型、转义、映射、数组与序列化，避免继续扩展手写解析器。
- **替代方案：** 手写解析器无法可靠覆盖需求；迁移其他 YAML crate 需先验证 API、维护状态与输出兼容性。
- **验证命令：** `cargo test features::application_config`、`cargo test features::mihomo_config`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings`。
- **风险与约束：** 配置可能包含 secret/TLS 私钥，不写日志或仓库；原子写入并在 Unix 使用 0600。损坏的自定义文件回退默认并显示错误。
- **回退策略：** 配置模块隔离依赖，可替换实现；回退不得删除用户 `settings.yaml` 或 `application.yaml`。
- **关联文档：** `docs/decisions/0006-mihomo-yaml-persistence.md`、`docs/designs/gpui-kit-mihomo-persistence.md`。

### rusqlite（SQLite）

- **状态：** 已采用。
- **用途：** 保存订阅名称、URL、User-Agent、启用状态、响应头解析出的用量/过期信息、更新时间、错误信息和唯一本地文件名。
- **版本策略：** `rusqlite = { version = "0.32", features = ["bundled"] }`；lockfile 锁定实际版本，升级时核对 SQLite 版本与 rusqlite 迁移说明。
- **使用范围：** 仅 `src/features/subscription_manager/`；页面通过订阅仓库接口访问，不直接写 SQL。
- **禁止范围：** 不用于 Mihomo 程序配置、内核元数据或通用键值存储；不把数据库路径传给 UI 层拼接。
- **选择理由：** 嵌入式事务和唯一约束适合本地订阅元数据；`bundled` 避免依赖系统 SQLite，提升跨平台一致性。
- **替代方案：** YAML/JSON 文件实现简单，但缺少事务和唯一约束；系统 SQLite 可减少编译时间但增加平台差异。
- **官方文档：** https://docs.rs/rusqlite/、https://www.sqlite.org/docs.html
- **依赖入口：** `Cargo.toml` 的 `rusqlite`；数据库文件为应用数据目录 `subscriptions.sqlite3`。
- **验证命令：** `cargo test features::subscription_manager`、`cargo check`、`cargo clippy --all-targets --all-features -- -D warnings`。
- **风险与约束：** `bundled` 增加首次编译时间；订阅内容可能敏感，不写日志或仓库；删除订阅必须同时处理数据库记录和本地文件。
- **升级策略：** 仅在需要 SQLite 新特性或安全修复时升级；升级后运行订阅仓库测试和完整质量门禁。
- **回退策略：** 可移除订阅模块并保留数据库/文件；回退不得自动删除用户订阅数据。
- **关联文档：** `docs/decisions/0007-subscription-sqlite-flat-mihomo-config.md`。

### base64

- **状态：** 已采用。
- **用途：** 解码 Base64 编码的远程订阅正文，再按 YAML 验证并保存明文配置。
- **版本策略：** `base64 = "0.22"`；lockfile 锁定补丁版本。
- **使用范围：** 仅 `src/features/subscription_manager/`。
- **禁止范围：** 不用于其他配置或网络协议字段。
- **选择理由：** 成熟实现覆盖 padding、字符集和错误边界；避免手写解码。
- **替代方案：** 手写解码可减少依赖，但容易引入边界错误。
- **官方文档：** https://docs.rs/base64/
- **依赖入口：** `Cargo.toml` 的 `base64`。
- **验证命令：** `cargo test features::subscription_manager`。
- **风险与约束：** Base64 解码成功不代表 YAML 合法，必须继续通过 serde_yaml 验证。
- **升级策略：** 跟随兼容版本升级并运行订阅解析测试。
- **回退策略：** 移除 Base64 支持会影响需求，不建议；如回退必须先发布格式说明。
- **关联文档：** `docs/decisions/0007-subscription-sqlite-flat-mihomo-config.md`。

### fancy-regex（出口分组的正则）

- **状态：** 已采用（见 `docs/decisions/0035-regex-for-exit-groups.md` ✓）。
- **用途：** 出口分组挑节点的正则 ✓（普通正则 ✓ 加上前后查找 ✓）✓。
- **版本策略：** `fancy-regex = "0.20.0"` ✓，以 lockfile 为准 ✓。
- **使用范围：** 仅 `src/features/node_groups/` ✓；编好的正则留在进程里 ✓（带锁的表 ✓）✓。
- **禁止范围：** 不在别的模块里用正则 ✓（节点名和订阅名的匹配 ✓ 仍然是「包含」✓）。
- **选择理由：** 用户给的分组清单里的正则 ✓ 原样就能用 ✓（其中一条用了前查找 ✓）✓。
- **替代方案：** 用 `regex` ✓ 并把那条拆成两个条件 ✓（没有新依赖 ✓，但清单里的正则 ✗ 用不了 ✓）；
  自己写正则引擎 ✗（边角太多 ✗）。
- **许可证：** MIT ✓（已在 crates.io 核对 ✓）。
- **风险与约束：** 前后查找是回溯的 ✓ → 写得不好的正则会慢 ✓ → 它自带回溯上限 ✓。
- **验证命令：** `cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -D warnings` ✓。
- **升级策略：** 随项目一起升 ✓；换库之前 ✓ 先看清单里的正则还能不能用 ✓。

### mimalloc

- **状态：** 已采用（2026-12-08，见 `docs/decisions/0041-gpui-fast-engine-and-mimalloc.md`）。
- **用途：** 全局分配器。程序画每一帧都要分配和释放大量小对象，mimalloc 把释放的内存留在自己的页里，工作集更稳定。
- **版本策略：** `mimalloc = "0.1"`（实际 0.1.52）；默认特性，不开 `secure`、`override`。
- **使用范围：** `src/main.rs` 的 `#[global_allocator]`；`src/memory.rs` 在主窗口关闭时调用 `mi_collect(true)`，把空闲的页还给系统（不在 `libmimalloc-sys` 的默认接口里，所以自己声明这个外部函数；不开它的 `extended` 特性，免得再带一个 `cty`），并在 macOS 上同时调用系统 libc 的 `malloc_zone_pressure_relief(null, 0)` 让系统 malloc 区（文字系统、框架窗口等）归还可回收页（`docs/plans/dock-icon-and-memory-relief.md`）；内核服务助手（`--core-service`）同一个可执行文件，也用它。
- **禁止范围：** 业务模块不直接引用；不换用别的分配器。
- **选择理由：** 用户点名；接口是标准的 `GlobalAlloc`，接入一行。
- **实测代价（2026-12-08）：** 同一条件下比系统分配器多约 46 MB 提交内存、约 9 MB 工作集，空闲 CPU 没有变好；`MIMALLOC_ARENA_EAGER_COMMIT=0`、`MIMALLOC_PURGE_DELAY=0` 没有改善。用户决定保留。
- **替代方案：** jemalloc（同类，未选）；系统分配器（现状）。
- **官方文档：** https://docs.rs/mimalloc/0.1.52
- **依赖入口：** `Cargo.toml` 的 `mimalloc`；它带 `libmimalloc-sys`（一段 C 代码）。
- **验证命令：** `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings`；运行程序量工作集与私有内存。
- **风险与约束：** 构建时间变长；许可证 MIT；macOS 目标未在本机验证。
- **回退策略：** 删掉依赖和 `#[global_allocator]`，回到系统分配器；没有数据迁移。

### gpui-component 与 tree-sitter

- **状态：** 已移除 ✓（2026-11-25，见 `docs/decisions/0034-drop-tree-sitter-dependency.md` ✓）。
  `gpui-component` ✓ 仍然经 `gpui-kit` ✓ 用着 ✓，只是不再直接依赖 ✓。
- **原因：** 内置的代码编辑器（运行时配置查看器 ✓）已经没有了 ✓，运行时配置现在用系统的编辑器
  打开 ✓；那份直接依赖只是为了 `tree-sitter-yaml` ✓，于是白带着 5 个 crate ✓ 和一次 C 编译 ✓。
- **验证命令：** `cargo tree -i tree-sitter`（应当找不到 ✓）、`cargo tree -i gpui-component -d`
  ✓（只有一份 ✓）。
- **以后要内置代码编辑器的时候** ✓：把 `gpui-component` ✓ 和 `tree-sitter-yaml` ✓ 加回来 ✓，
  写新的 ADR ✓。
- **关联文档：** `docs/decisions/0009-tree-sitter-yaml-highlighting.md`（前提没了 ✓）、
  `docs/decisions/0034-drop-tree-sitter-dependency.md` ✓。

### rustls 与 rustls-native-certs

- **状态：** 已采用（见 `docs/decisions/0032-handshake-delay-with-rustls.md`）。
- **用途：** 测试页自己量线路的往返时间：连上代理、开隧道、和站点做完一次完整的 TLS 握手，量到
  握手结束；这样数字和别的客户端（clash-verge）的延迟是同一个口径。
- **版本策略：** `rustls = { version = "0.23", default-features = false, features = ["ring",
  "std", "tls12"] }`、`rustls-native-certs = "0.8"`；两者都已在依赖树里（reqwest 的
  `rustls-tls` 特性拉入），只是变成直接依赖，没有新增 crate；升级随 reqwest 一起。
- **使用范围：** 仅 `src/features/handshake/`；对外只有 `connection_time(proxy, url)` 一个接
  口，rustls 的类型不出模块。
- **禁止范围：** 页面和其他功能模块不得直接依赖 rustls；不得用它做别的 TLS 用途（下载、订阅
  仍走 reqwest）。
- **选择理由：** 口径要与 clash-verge 一致（TLS 握手时间），并且能和节点页的延迟横向比较；不用
  rustls 就只能量到响应头（首字节），那是站点快慢而不是线路快慢。
- **替代方案：** 只发 TLS ClientHello 等第一个字节（不用 rustls，数字偏小，与参照实现不一致）；
  继续用 reqwest 量首字节（正是要换掉的）；用内核的 `/proxies/{name}/delay`（按节点测，站点
  走的出口可能不同）。
- **官方文档：** https://docs.rs/rustls/、https://docs.rs/rustls-native-certs/
- **依赖入口：** `Cargo.toml` 的 `rustls` 与 `rustls-native-certs`。
- **验证命令：** `cargo test features::handshake`、`cargo check --all-targets`、`cargo clippy
  --all-targets --all-features -- -D warnings`、`cargo test`；运行应用看测试页的「耗时」。
- **风险与约束：** 证书用系统证书库，某个站点的证书不在库里时握手失败，那一格留空；TLS 握手比
  发一个请求慢，一次检测要多开一次连接；rustls 0.23 与 ring 的许可证为 Apache-2.0 OR ISC OR
  MIT / ISC，均未撤回。
- **升级策略：** 随 reqwest 升级；升级后确认握手仍能做完、证书库仍能读到。
- **回退策略：** 去掉两个直接依赖，把「耗时」改回首字节时间，删掉 `src/features/handshake/`；
  没有数据迁移。
- **关联文档：** `docs/decisions/0032-handshake-delay-with-rustls.md`、`docs/plans/handshake-delay.md`、
  `docs/designs/handshake-delay.md`。

### windows（Windows 平台，直接依赖）

- **状态：** 已采用（见 `docs/decisions/0038-windows-crate-for-core-process.md`）。
- **用途：** Windows 上核对内核进程的身份（`OpenProcess` + `QueryFullProcessImageNameW`）、
  停掉内核（`TerminateProcess`）、起子进程不弹控制台窗口（`CREATE_NO_WINDOW`）；
  以及日志时间用的本地时间（`GetTimeZoneInformation` + `SystemTimeToTzSpecificLocalTime`）。
- **版本策略：** `windows = { version = "0.62", features = ["Win32_Foundation",
  "Win32_System_SystemInformation", "Win32_System_Threading", "Win32_System_Time"] }`，
  只在 `cfg(target_os = "windows")` 下依赖；0.62.2 已在 lockfile 里（经 gpui-pre-windows），
  不新增 crate。
- **使用范围：** 仅 `src/features/core_manager/process.rs` 与 `src/features/logging/datetime.rs`；
  类型不外泄。
- **禁止范围：** 页面和其他功能模块不得直接用它；不得用它做别的事（窗口、托盘已有各自的库）。
- **选择理由：** `tasklist` 拿不到进程完整路径，身份核对会变弱；`wmic` 已被移除；
  PowerShell 每次探测要几百毫秒。
- **许可证：** MIT OR Apache-2.0。
- **验证命令：** `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- **风险与约束：** Windows 没有 SIGTERM，停止内核是直接终止；路径比较要忽略大小写。
- **回退策略：** 换回 `tasklist`/`taskkill` 并去掉依赖；macOS/Unix 不受影响。

### ttf-parser 与 tiny-skia（菜单栏的字）

- **状态：** 已采用（见 `docs/decisions/0043-menu-bar-speed-picture.md`）。
- **用途：** macOS 菜单栏图标上的上下行速度 ✓：`ttf-parser` 读出系统字体的字形
  轮廓 ✓，`tiny-skia` 把轮廓填成像素 ✓，程序再把像素与图标合成一张模板图 ✓。
- **版本策略：** `ttf-parser = "0.25"` ✓、`tiny-skia = "0.12"` ✓；两者都已在
  lockfile 里 ✓（经框架的文字排版 ✓），不新增 crate ✓。
- **使用范围：** 仅 `src/menu_bar_speed.rs` ✓。
- **禁止范围：** 不得用它做界面上的文字排版 ✓（界面用 GPUI Kit 的文字 ✓）。
- **选择理由：** 菜单栏的状态项只有一行标题 ✓，两行字只能画进图里 ✓；用纯 Rust 画，
  这段代码在每个系统上都能编 ✓、都能验 ✓，而 AppKit 的画法只能在 macOS 上验 ✓。
- **替代方案：** AppKit 的 `NSAttributedString` ✓（macOS 上字形最原生 ✓，但只有
  macOS 上能编能验 ✓）；手写点阵字 ✓（不依赖字体文件 ✓，但字形难看 ✓）——都没选 ✓。
- **官方文档：** <https://docs.rs/ttf-parser> ✓、<https://docs.rs/tiny-skia> ✓。
- **依赖入口：** `Cargo.toml` 的 `[dependencies]` ✓。
- **验证命令：** `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、
  `cargo clippy --all-targets --all-features -- -D warnings` ✓。
- **风险与约束：** 字的形状取决于系统的字体文件 ✓；系统没有字体时菜单栏没有速度 ✓。
- **回退策略：** 去掉这两个依赖与 `src/menu_bar_speed.rs` ✓，菜单栏回到只有图标 ✓。

### release 编译配置

- **状态：** 已采用（见 `docs/plans/release-profile-size.md`）。
- **配置：** `Cargo.toml` 的 `[profile.release]`：`opt-level = "s"`、`lto = "fat"`、
  `codegen-units = 1`、`strip = "symbols"`。
- **用途：** 把交出去的 exe / app 压小；行为不变。
- **实测（2026-12-06，Windows x86_64）：** 49,856,512 → 32,102,912 字节（−35.6%）；
  构建 8 分 49 秒 → 25 分 53 秒。
- **风险与约束：** 构建时间约为原来的三倍；`opt-level = "s"` 偏体积，界面渲染可能略慢（未实测）。
- **回退：** 删掉 `[profile.release]` 一段即可。

### 构建目标

- **状态：** 已采用（见 `docs/decisions/0042-windows-arm64-build.md`）。
- **目标：** macOS arm64（`aarch64-apple-darwin`）、Windows x64
  （`x86_64-pc-windows-msvc`）、Windows arm64（`aarch64-pc-windows-msvc`）。
- **产物：** `dist/ClashHub-<版本>-macos-arm64.zip`、
  `dist/ClashHub-<版本>-windows-x86_64.zip`、
  `dist/ClashHub-<版本>-windows-arm64.zip`。
- **入口：** `scripts/build-windows.ps1`（`-Arm64` 选架构 ✓）、
  `scripts/build-macos-app.sh`；CI 在 `.github/workflows/build.yml` 的
  `windows` ✓、`windows-arm64` ✓、`macos` ✓ 三个 job 里。
- **工具链：** `rust-toolchain.toml` 不写目标 ✓；ARM64 的目标由那个 job 自己装
  （`rustup target add aarch64-pc-windows-msvc` ✓），打包脚本缺目标时只说清楚、
  不自动装 ✓。
- **风险与约束：** ARM64 的构建要 MSVC 的 ARM64 生成工具与 SDK 的 ARM64 库 ✓；
  GPUI Fast 的 D3D11 后端用 SDK 里的 `fxc.exe` 编着色器 ✓，在 x64 上交叉编译时
  可能要用 `GPUI_FXC_PATH` 指到 x64 的 `fxc.exe` ✓（未实测 ✓）。
- **回退：** 删掉 CI 的 ARM64 job 与脚本里的 `-Arm64` 分支 ✓。

## 技术登记模板

新增一项技术时，按需复制下面的结构并填写完整：

### 技术名称

- **状态：** 评估中 / 已采用 / 弃用中 / 已移除
- **用途：** 要解决的具体问题
- **版本策略：** 精确版本、兼容范围、升级频率和锁定策略
- **使用范围：** 哪些 crate、模块或页面可以使用
- **禁止范围：** 哪些模块不应直接依赖它
- **选择理由：** 与项目目标相关的可验证理由
- **替代方案：** 至少一个候选项及未选择原因
- **官方文档：** 与采用版本匹配的文档、迁移指南和示例
- **依赖入口：** Cargo.toml、配置文件或构建脚本位置
- **验证命令：** 格式化、构建、测试、静态检查、安全/许可证检查
- **风险与约束：** 兼容性、跨平台、性能、体积、安全、许可证、维护状态
- **升级策略：** 何时升级、升级前后需要检查什么
- **回退策略：** 如何禁用、替换或回滚
- **关联文档：** 架构、ADR、计划、设计和 UI 区域映射

## 依赖边界建议

- 页面代码不应直接承担数据库、网络或文件系统适配细节。
- 外部技术优先放在 `infrastructure/` 或对应的适配模块中。
- 业务规则放在 `features/` 或 `domain/`，尽量避免依赖具体 UI 框架。
- 若技术只服务一个功能，先限定在该功能内；确认需要共享后再抽取公共接口。
- 不要为了“架构完整”提前引入未使用的框架或重复功能的依赖。
