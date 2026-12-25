# 0050：为 gpui-fast-windows 0.1.23 打帧调度补丁（本地 vendor）

## 背景

- 用户打开 release 包后主窗口「不能操作」；进一步观察：点击菜单后画面不变，把窗口最小化再恢复，页面才变成刚点的那一页。
- 隔离数据目录 + 全屏抓屏复现：真实点击侧栏后抓屏与点击前逐像素相同（0% 差异）；最小化恢复后差异 29.33%，显示点击后的页面。说明输入与 GPUI 状态更新正常，问题只在「窗口不再重绘」。
- 根因在 `gpui-fast-windows 0.1.23` 的按需帧调度（`src/platform.rs` VSync 线程循环）：窗口创建时 `open_window()` 在 `ShowWindow` 之前就 `FrameRequest::start()` 唤醒线程，线程醒来看到窗口尚未显示（不可呈现）就跳过，却没有取走 `fast_frame_request.pending`；`FrameRequest::request()` 只在 pending 为 false 时才唤醒线程，于是此后的所有帧请求都不再唤醒 VSync 线程，不再 `RedrawWindow`/`WM_PAINT`，画面停在第一帧，直到系统强制重绘（最小化恢复、分辨率/DPI 变化等）。
- 之前用 `PrintWindow(PW_RENDERFULLCONTENT)` 截图能看到新页面，掩盖了屏幕未更新的现象。crates.io 上 `gpui-fast-windows` 最新仍是 0.1.23（`cargo search` 确认），没有上游修复版本。

## 决策

1. **把 `gpui-fast-windows 0.1.23` 源码放进仓库 `vendor/gpui-fast-windows/`**，根 `Cargo.toml` 用 `[patch.crates-io]` 指向本地路径；版本保持 0.1.23，不改 `gpui-kit` 版本/特性，不引入新 crate。
2. **只改 `vendor/gpui-fast-windows/src/platform.rs` 的 VSync 线程循环**：每轮先 `take_request` 取走并清掉该窗口的帧请求，再判断 `presentable`；不可呈现时丢弃本次请求并清 `frame_signal`，可呈现且本次有请求才记录 `frame_signal` 并 `RedrawWindow(RDW_INVALIDATE)`。保证 `pending` 不会在一次已被线程观察过的唤醒后继续停在 true。
3. **业务代码零改动**：`src/` 一行不改；修复后帧调度回到库原本设计的按需重绘。
4. 记录到 `docs/technology/stack.md` 与 `docs/architecture.md`；等上游发布含修复的新版本后再评估移除 vendor 补丁。

## 候选方案与后果

- **只修业务代码绕过**（例如定时 `InvalidateRect`/最小化恢复刷新）：不采用。帧调度仍然死在库的 `pending` 标志上，业务层只能周期性强制原生重绘，浪费 CPU 且其他 GPUI 交互（hover、滚动、动画、输入）仍不会即时呈现；属于治标。
- **等上游更新**：crates.io 目前无新版本；用户现在就要用 release 包，不可行。
- **vendor 整个 gpui-fast-windows 0.1.23 并打 1 处补丁**（采用）：改动最小、行为与上游设计一致，不新增依赖；代价是仓库多约 0.7 MB 第三方源码，升级 `gpui-kit` 时要同步评估 patch 是否仍需要。
- **回退策略**：删除根 `Cargo.toml` 的 `[patch.crates-io]` 与 `vendor/gpui-fast-windows`，即回到 crates.io 的 0.1.23（问题会复现）。

## 验证

- 修复前基线（release 包，隔离数据目录，全屏抓屏）：点击侧栏后差异 0%，最小化恢复后差异 29.33%，画面为点击后的节点页（`.tools/rs-0-before.png`、`rs-1-afterclick.png`、`rs-2-restored.png`）。
- 修复后（dist 新 exe，隔离数据目录，1920×1080 @100%，全屏抓屏）：无输入 1.4 秒差异 10.9%（图表在走）；点击「节点」33.2%、「订阅」33.15%、「首页」11.21%，画面立即切到对应页并正确高亮侧栏；最小化恢复后再点「节点」30.87%，同样立即更新。
- 门禁 `scripts/check.ps1` 四项退出码全 0（846 通过 / 0 失败 / 2 忽略）；`scripts/build-windows.ps1` 退出码 0（重新打包 dist 与 zip）。

## 后续：上游修复与补丁退役（2026-12-21）

- `gpui-kit 1.1.0` 依赖 `gpui-fast 0.1.24`、`gpui-fast-platform 0.1.24` 与 `gpui-fast-windows 0.1.24`；0.1.24 的 `src/platform.rs` VSync 线程循环已原生包含同一修复（不可呈现时取走并丢弃帧请求、清 `frame_signal`）。
- 升级后删除根 `Cargo.toml` 的 `[patch.crates-io]` 段，并用 `git rm -r vendor/gpui-fast-windows` 移除本地副本；`Cargo.lock` 解析到 crates.io 的 `gpui-fast-windows 0.1.24`（`cargo tree -i gpui-fast-windows` 只一份，经 `gpui-fast-platform` 引入）。
- 本 ADR 上的决策与验证记录保留为历史；只有回退到 `gpui-kit 1.0.0` 时才需要恢复 vendor 与 patch（见 ADR 0051）。
