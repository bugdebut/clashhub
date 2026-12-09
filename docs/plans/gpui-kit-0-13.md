# GPUI Kit 升到 0.13.0

## 规划

**为什么**

GPUI Kit 0.13.0（2026-12-07 发布）是 0.12.0 之后的 minor 版本：底层换成 gpui-pre 0.3.16 与
GPUI Fast 0.1.22；`open_window` 变成异步；对话框返回 `DialogId`；编辑器（inlay hints）、
输入框（多选保存与恢复、Tab 与撤销分组）、表格（多列排序、冻结行、表头背景）、Markdown 与
无障碍都有更新。用户要求先升级再构建本机 release 包。

**目标**

`gpui-kit` 从 `0.12.0` 升到 `0.13.0`（正式依赖与开发依赖同版本），四道门禁全绿，依赖树里
`gpui-kit` 与 `gpui-component` 各只有一份，然后构建出 macOS 应用包。

**不做的事**

- 不换界面引擎特性，不引入 WebView、tree-sitter、speech 等特性。
- 不升级别的依赖，不改工具链渠道（0.13.0 要求 Rust ≥ 1.100，本机 stable 1.100.1 已满足）。
- 不改页面与区域 ID，不动 `docs/ui-map.md` 与 `ui-regions.json`（没有页面或区域变化）。

**验收标准**

1. `Cargo.toml` 两处 `gpui-kit = "0.13.0"`，lockfile 更新。
2. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 通过。
3. `cargo tree -i gpui-kit -d`、`cargo tree -i gpui-component -d` 各只有一份；
   `cargo tree -i tree-sitter` 找不到。
4. 0.13.0 的破坏性改动逐条核对（见下）。
5. 主窗口、菜单栏面板、面板里点报告三条路径在异步开窗后行为不变（见设计）。
6. `scripts/build-macos-app.sh` 产出 `dist/ClashHub.app`。

**0.13.0 的破坏性改动与项目的关系**

| 改动 | 项目是否受影响 |
|---|---|
| `open_window` 异步：返回 `Task<Result<(AnyWindowHandle, Entity<V>)>>`，构造器要 `'static`，任务被丢弃会取消开窗 | 是：`src/tray.rs`（主窗口）、`src/panel.rs`（菜单栏面板）、`src/pages/render_tests.rs`（页面测试）三处 |
| `open_dialog` / `open_alert_dialog` 返回 `DialogId` | 是：`src/pages/` 下十处调用；多数已是语句，个别闭包尾部要补 `;`；项目没有用 `open_alert_dialog` |
| tree-sitter 0.27（`LanguageConfig` 等类型变化） | 否：项目已移除 tree-sitter（ADR 0034） |
| `TextMark` 新增 `script` 字段、`BlockNode::Root` 新增 `align` / `indent` | 否：项目不构造也不匹配这些类型 |
| `gpui_shell::ComponentWindowOpener` 改成装箱 `FnOnce` 并返回 `Task` | 否：项目有自己的 `src/ui/shell.rs`，不用 `gpui_shell` |
| 布局引擎换版本（taffy 0.15 → 0.16）：百分比高度遇到「高度由内容决定」的父元素时不再回退到窗口高度 | 是：`src/app.rs` 的根元素没有尺寸，外壳高度塌掉，左侧导航占着宽度却没有高度；根元素补 `size_full()` 修复 |

**影响面**

- 依赖树：gpui-pre 0.3.15 → 0.3.16，GPUI Fast 0.1.20 → 0.1.22，gpui-kit / gpui-component /
  gpui-base / gpui-kit-assets 0.12.0 → 0.13.0。
- 代码：`src/tray.rs`、`src/panel.rs`、`src/pages/render_tests.rs` 三处开窗；`src/pages/` 里的对话框调用。
- 行为：GPUI Fast 下菜单、弹层、下拉与提示可以超出窗口；小版本会改组件行为（表格、标签页、
  菜单、弹窗、滚动条），要靠页面渲染测试与手动看页面确认。
- 构建：首次编译要重新编整棵 UI 依赖树；release 构建带整包 LTO。

**替代方案**

- 留在 0.12.0：不升就没有风险，但拿不到 0.13.0 的修复；用户要求升级。
- 只改版本号不动代码：不可行，`open_window` 的签名变了，编译不过。

**风险**

- 异步开窗改变了「开窗后立刻有窗口句柄」的时序：主窗口句柄、面板句柄现在要等任务完成才有。
  `show_report` 依赖开窗后立刻拿到应用实体，必须改成等窗口真正打开再标记，否则报告卡片
  不会被标记（功能回归）。
- 开窗进行中再次请求会开出第二个窗口，需要加「正在打开」的标记挡住。
- 页面测试要等异步开窗完成；0.13.0 的 `TestAppContext::add_window` 仍是同步的，但它不包
  `Root`，而页面测试要 `WindowHandle<Root>`，等待方式要在编码时按 0.13.0 的测试接口确认。
- 组件行为的小版本变化只能靠页面渲染测试和手动看页面发现。
- 许可证 Apache-2.0，未变。

**版本策略与回退**

`gpui-kit = "0.13.0"`（正式依赖与开发依赖同版本）。回退：`Cargo.toml` 改回 `"0.12.0"` 并
`cargo update -p gpui-kit --precise 0.12.0`，同时还原三处开窗与对话框的改动；没有数据迁移。

## 结果（2026-12-09，macOS arm64，rustc 1.100.1）

- `Cargo.toml` 两处 `gpui-kit = "0.13.0"`；lockfile 更新：gpui-kit / gpui-component / gpui-base /
  gpui-kit-assets 0.13.0，gpui-pre 0.3.16，GPUI Fast 0.1.22（taffy 0.15.1 → 0.16.1 等随之更新；
  gpui-pre-collections、gpui-pre-ztracing、iana-time-zone 移出，gpui-pre-d3d11、jiff 进锁文件）。
- 代码改动：`src/tray.rs`（主窗口与报告跳转等开窗任务，加「正在打开」标记）、`src/panel.rs`（面板等
  开窗任务，加「正在打开」标记）、`src/pages/render_tests.rs`（页面测试 `run_until_parked` 后取任务
  结果）、`src/app.rs`（根元素补 `size_full()`）。对话框的十处调用一处没改。
- 升级后左侧导航不显示（用户报告）：0.13 的布局引擎不再让「高度由内容决定」的父元素里的百分比高度
  回退到窗口高度，应用的根元素没有尺寸，外壳高度塌掉，导航占着宽度却没有高度，所以什么都不画。
  定位：页面测试里观察到的元素只有 4 个（没有导航），给根元素加 `size_full()` 后回到 35 个。
  加了回归测试 `the_sidebar_lists_the_pages`：去掉这行修复时它失败（报「左侧导航里没有「首页」」），
  带上修复时通过。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（681 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- 依赖树：`cargo tree -i tree-sitter` 找不到（退出码 101）；`cargo tree -i gpui-pre` 找不到
  （nothing to print）；锁文件里 gpui-kit、gpui-component、gpui-base、gpui-kit-assets 各只有一份 0.13.0。
- release 包：`scripts/build-macos-app.sh` 产出 `dist/ClashHub.app`（arm64，27 MB）：第一次 6 分 57 秒，
  修掉导航后重建 3 分 57 秒。
- 最小运行验证：启动重建后的包，日志写出「程序启动（版本 0.1.0）」、帧监视器报告窗口在出帧、
  无障碍激活，没有错误记录；验证后结束了这个实例。
- 未运行：手动看主要页面与左侧导航、面板开合、面板里点报告（这个环境截屏被系统拒绝，只能看日志和测试）。
