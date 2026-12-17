# 菜单栏图标改走 objc 直设 NSImage：规划

## 目标

用户拍板（2026-12-15，基准见 `docs/plans/menu-bar-icon-objc-bench.md`）：

1. 菜单栏测速图标的更新改走基准里的 **C 路径**——直接用 objc 设
   `NSStatusItem` 按钮的 `NSImage`（`NSBitmapImageRep` 装原始 RGBA），
   不走 `tray-icon` 的 RGBA→PNG→`NSImage::initWithData` 往返；
   **每次更新包一层 `objc2::rc::autoreleasepool`**（基准里不排池时这条路径的
   进程占用约 +34 KB/次线性上涨，套池后 100 次只 +0.28 MB）。
2. **刷新间隔与状态浮窗对齐**：浮窗在每个「状态真的变了」的样本上画（标签变了才写），
   菜单栏也改成同一触发点、同一「两行变了就画」规则，不再被 `carry` 里的
   2 秒重绘闸门（`REPAINT_SLOW`）或 `SPEED_INTERVAL` 的 1 秒时间门挡住。
3. **熄屏等情况下，浮窗也停止更新**：浮窗与菜单栏用同一道
   `screen::is_asleep()` 门；浮窗已有这道门但没有状态翻转日志，补上（与菜单栏
   的日志对仗），方便从日志确认「熄屏期间一次都不画」。

## 验收标准

1. 菜单栏测速的换图在 macOS 上不再调用 `tray_icon::TrayIcon::set_icon_templated`
   （每次更新）；由 objc 直接设按钮 `NSImage`，且整次更新（render + 造图 + setImage）
   在一个 `autoreleasepool` 里。
2. 图标仍是模板图（`setTemplate(true)`）、高度 22 pt 等比缩放、`ImageLeft`；
   点击区域（tray-icon 的 `TrayTarget` 子视图）跟着按钮帧同步，左右键行为不变。
3. 菜单栏与浮窗的刷新落在同一拍：`core_stats::carry` 每个有变化的样本都调
   `floating_window::paint_the_numbers` 与 `tray::paint_the_speed`；
   两边各自「标签没变就不画」；菜单栏不再有时间间隔门。
4. 熄屏（`screen::is_asleep()`）时两边都不画；日志在状态翻转时各写一行
   （`[tray]` 与 `[float]`），不每秒刷日志。
5. 普通按钮/文字/阈值/浮窗布局都不变：低于 1 KB/s 仍写 `0B` / `0 B/s`。
6. 门禁四道全 0（`scripts/check.sh`，如实报告退出码）；release 重建并原子安装到
   `/Applications/ClashHub.app`，内核服务进程不动。

## 影响的区域与模块

- 页面 / 区域 ID：无（菜单栏图标与状态浮窗不在 `docs/ui-map.md` 的区域表里，
  页面内容一个字不改）。
- 模块：
  - `src/tray.rs`：新增 macOS objc 换图助手（autoreleasepool 包住）、
    `restore_the_icon` 改走同一助手、`TrayTarget` 去掉 `last_paint`、
    删 `SPEED_INTERVAL`、`needs_painting` 只看两行是否变了。
  - `src/features/core_stats/mod.rs`：`carry` 每个有变化的样本都调
    `paint_the_speed`（与浮窗并排），`refresh_windows` 仍按原节奏。
  - `src/floating_window/mod.rs`：熄屏门加状态翻转日志。
  - 测试：`tray::tests` 更新为新规则；其他现有测试不动。

## 风险

- **点击区域**：tray-icon 把点击转发的 `TrayTarget` 子视图加在按钮上，尺寸靠私有
  `update_dimensions()` 在每次换图后设成 `button.frame()`。绕开它之后我们必须在
  设完图后把按钮的子视图帧同步一遍（只对按钮的 `subviews` 逐个 `setFrame`），
  否则图标变宽时右半边点不到。这是对 tray-icon 内部结构（一个子视图）的依赖，
  tray-icon 锁在 0.26，升级时要重新核对。
- **模板图的像素格式**：`render()` 产出黑色 + alpha 的直角 RGBA（图标像素 RGB 全 0，
  字母只改 alpha），用默认（premultiplied）位图格式与基准 C 路径一致；模板图只用
  alpha 通道，颜色不参与绘制。
- **改图失败**：拿不到主线程标记 / NSStatusItem / 按钮 / 位图时返回失败，不记
  `painted`，下个样本重试；菜单栏保留上一张图。
- **性能**：C 路径只省同步调用约 1 ms/次（8.1→6.8 ms），AppKit 重绘的大头不变；
  与浮窗对齐后菜单栏从 2 秒变成 1 秒，有流量时能耗回到「每秒一次」的量级（用户
  上一轮已拍板要每秒）。

## 步骤

1. `src/tray.rs`：objc 换图助手 + autoreleasepool；`restore_the_icon` 复用；
   去掉时间门与 `SPEED_INTERVAL`；更新测试。
2. `src/features/core_stats/mod.rs`：`paint_the_speed` 对齐浮窗触发点。
3. `src/floating_window/mod.rs`：熄屏日志与状态初始化。
4. `cargo fmt`；`scripts/check.sh` 四道报退出码。
5. release 重建、原子安装、重启程序、看日志与进程；记录进文档与 `CHANGELOG.md`。

## 验证情况

- **门禁**（`scripts/check.sh`）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、
  `cargo test` 退出码 0（**826 passed / 0 failed / 2 ignored**，其中
  `tray::tests::the_icon_is_drawn_again_only_when_the_lines_changed` 改为不依赖时间）、
  `cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。
- **release 重建与安装**：`scripts/build-macos-app.sh` 通过（2m30s），原子安装到
  `/Applications/ClashHub.app` 并重启；新实例 pid 13858，内核服务进程 pid 44193 全程未动。
- **新路径真的画上**：启动日志出现 `[tray] 菜单栏测速图标已画上（objc 直设 NSImage）`
  （2026-12-15 15:16:45.131），之后无 `[tray]` 警告；菜单栏图标数字未目视（本机没有截屏权限）。
- **内存**：在同一份换图/池实现、尚未加诊断日志的那次安装（pid 11810）上，经
  `127.0.0.1:7894` 连续制造 55 次每秒变化的流量（`speed.cloudflare.com` 不同字节数下载）
  让菜单栏与浮窗每秒换图：`footprint` 从 24 MB → 25 MB 后保持平线到结束后 6 秒仍是 25 MB；
  与基准里「不套池线性 +34 KB/次」对照，每次一层 `autoreleasepool` 已生效。
- **浮窗**：仍在桌面上（`owner=ClashHub layer=21 bounds=128x46`），日志无 `[float]` 错误；
  重启后的新实例（pid 13858）当时 20 MB，仅多一行首次画上的日志。
- **未实测**：熄屏（`pmset displaysleepnow`）下的停止更新与 `[tray]`/`[float]` 翻转日志
  需要先征得同意再熄屏，这次没有做；逻辑与菜单栏用同一道 `screen::is_asleep()` 门，代码同构。
