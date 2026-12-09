# 设计：GPUI Kit 0.13.0

## 变更点

- `Cargo.toml`：`[dependencies]` 与 `[dev-dependencies]` 的 `gpui-kit` 都改成 `"0.13.0"`，
  特性列表不变（`gpui-fast`、`component`、`assets`、`x11`、`web-threads`、`profiler`；
  开发依赖多一个 `test-support`）。
- `Cargo.lock`：由 cargo 重新解析。

## 异步开窗

0.13.0 的 `gpui_kit::open_window(options, cx, build)` 返回
`Task<Result<(AnyWindowHandle, Entity<V>)>>`：窗口在任务完成时才打开，任务被丢弃就取消开窗。

### 主窗口（`src/tray.rs`）

- `TrayTarget` 多一个 `opening: bool`（正在打开）。开窗前置为 `true`，任务成功后清掉并写入
  `window`，失败也清掉。
- `open_main_window(cx)` 与 `show_report(cx)` 走同一个内部函数，带一个「开窗后要不要标记报告」的参数：
  - 窗口句柄还在且活着：激活窗口、放进 Dock；要标记报告时立刻对应用实体调 `show_report`。
  - 正在打开：直接返回，不再开第二个窗口。
  - 否则：放进 Dock，置 `opening`，发起 `open_window`，再用 `cx.spawn` 等任务：成功时写 `window`、
    清 `opening`，要标记报告时对任务返回的应用实体调 `show_report`；失败时清 `opening`。
- 窗口构造器保持原样（创建应用实体、观察窗口大小）：它不借用任何局部变量，满足 `'static`。
- `watch_window_closed` 不变：按句柄 id 判断关掉的是不是主窗口，是则清 `window`。
- `app_entity(cx)` 不变：面板仍然从主窗口句柄取应用实体；句柄在窗口打开后才写入。

### 菜单栏面板（`src/panel.rs`）

- `PanelTarget` 多一个 `opening: bool`。`toggle` 在「正在打开」时直接返回。
- `open` 发起 `open_window` 后用 `cx.spawn` 等任务：成功时把句柄写进 `PanelTarget.window`，
  失败时清 `opening`。
- `PanelView` 失去焦点时自己关窗并清 `window`，不变。

### 页面测试（`src/pages/render_tests.rs`）

- 测试里的 `open` 要等异步开窗完成，才能拿到窗口句柄和内容实体。
- 0.13.0 说明 `TestAppContext::add_window` 仍是同步的，但它不包 `Root`，而页面测试要
  `WindowHandle<Root>`；所以优先用执行器等待 `open_window` 的任务，具体写法按 0.13.0 的测试
  接口确认（编码时核对，不凭猜测）。

## 对话框

`open_dialog` 现在返回 `DialogId`。项目的调用都是语句形式，编译时逐个核对：闭包尾部直接以
`open_dialog(...)` 结尾且要求返回 `()` 的地方补 `;`。项目不用 `open_alert_dialog`，也不需要
`close_dialog_by_id`。

## 边界

UI 框架仍然只在 `src/ui/`、`src/pages/`、`src/tray.rs`、`src/panel.rs`、`src/app.rs` 使用，
业务模块不直接依赖它；这次升级不改变这条边界。

## 数据流与状态

不变；只多了两处「正在打开」的状态。

## 错误与空状态

- 开窗失败：任务返回 `Err`，清掉「正在打开」，错误经 `detach_and_log_err` 进日志；不再像以前
  那样由 `if let Ok(...)` 静默跳过。
- 打开期间再次请求：忽略，不开第二个窗口。

## 测试策略

- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 依赖树：`cargo tree -i gpui-kit -d`、`cargo tree -i gpui-component -d`、`cargo tree -i tree-sitter`。
- 页面层的渲染测试（`src/pages/render_tests.rs`）在无屏幕窗口里画页面并模拟点击，
  能挡住大部分组件行为变化。
- 新增 `the_sidebar_lists_the_pages`：断言左侧导航的每个条目都画出来了。0.13 的布局引擎不再让
  「高度由内容决定」的父元素里的百分比高度回退到窗口高度，应用根元素缺尺寸时导航会整条消失。
- 手动：运行应用看主要页面；主窗口重复打开只出一个窗口；面板开合；面板里点报告卡片会打开主窗口并标记。
