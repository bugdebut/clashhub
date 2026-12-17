# 主窗口点击后画面不刷新（帧调度卡死）：设计

## 模块边界

- `vendor/gpui-fast-windows/`：`gpui-fast-windows 0.1.23` 的本地副本（来自本机 cargo 注册表缓存；除 `src/platform.rs` 外不改，清单与资源原样保留）。
- 根 `Cargo.toml`：新增
  ```
  [patch.crates-io]
  gpui-fast-windows = { path = "vendor/gpui-fast-windows" }
  ```
  版本仍是 0.1.23，满足 `gpui-fast-platform 0.1.23` 对 `gpui-fast-windows` 的约束；`Cargo.lock` 不换版本。
- 业务代码（`src/`）不改。

## 修复逻辑（`src/platform.rs` VSync 线程循环）

原逻辑：

1. `presentable = is_window_presentable(hwnd)`，变化时投递 `WM_GPUI_PRESENTABILITY_CHANGED`；
2. `!presentable` → `frame_signal.take(); continue`（**未取走** `fast_frame_request`，pending 保持 true）；
3. `take_request(...)` 为 false → continue；
4. 记录 `frame_signal` → `RedrawWindow(RDW_INVALIDATE)`。

改为：

1. 同上；
2. 每个窗口每轮都先 `let requested = take_request(hwnd, &hwnd.fast_frame_request)`；
3. `!presentable` → `frame_signal.take(); continue`（本次请求被丢弃，但 pending 已清 0）；
4. `!requested` → continue；
5. 同上（记录 `frame_signal` 并 `RedrawWindow`）。

不变量：`FrameRequest.pending == true` 只表示「有一次尚未被 VSync 线程观察到的唤醒」。线程观察过（无论窗口能否呈现）就清 0，之后任意一次 `request()` 都会重新唤醒线程。这样修复前「启动时窗口尚未显示 → 唯一一次唤醒被跳过 → pending 卡死」不再发生。

## 并发与恢复

- `FrameWake` 用自己的互斥量保护唤醒标志：`request()` 若发生在 `take_request` 之后，pending 由 false→true 并 `wake.request()`，VSync 线程不会睡过去；若发生在 `take_request` 之前（pending 已是 true），则由本次 take 消费。没有丢唤醒窗口。
- 窗口恢复可呈现（还原/显示）时，Windows 发 `WM_SHOWWINDOW`/`WM_PAINT`/`WM_SIZE`，`draw_window` 走 GPUI 的 `request_frame` 并渲染，`draw_composed` 末尾 `schedule_frame` 再次 `request()` 唤醒线程；线程把 `presentable` 从 false 换到 true 并投递可见性消息、执行一次 `RedrawWindow`，此后按需帧调度恢复正常。

## 错误 / 边界状态

- 最小化/隐藏/虚拟桌面切换期间：唤醒会被消费并丢弃，不重绘（保持 `WindowVisibility::Hidden` 的承诺），窗口不白耗 GPU。
- 关闭中的窗口：`take_request` 里已有 `IsWindow` 检查，沿用。
- 不改变任何 API、消息或状态结构，仅调整取请求的先后顺序。

## 测试策略

- 真机复现脚本 `.tools/repro-stale.ps1`：复制 `%APPDATA%\clashhub` 到隔离目录，改 `auto-launch: false`、`core-auto-start: false`、`floating-window: false`（不碰用户内核与 TUN），清 `__COMPAT_LAYER` 后启动 release；用 `CopyFromScreen` 抓客户端区像素、真实 `SendInput` 点击侧栏，比较点击前/点击后/最小化恢复后的差异比例。
  - 修复前基线：点击后 0%，最小化恢复后 29.33%（已记录，截图 `.tools/rs-0-before.png`、`rs-1-afterclick.png`、`rs-2-restored.png`）。
  - 修复后断言：点击后差异 > 1%（立即更新），并扩展到连续两次切换与恢复后再点击。
- 修复后结果（dist 新 exe，1920×1080 @100%，隔离数据目录）：无输入 1.4 秒画面随图表更新（差异 10.9%）；真实点击「节点」差异 33.2%、「订阅」33.15%、「首页」11.21%，画面分别切到对应页且侧栏高亮正确（`.tools/vf-1-node.png`、`vf-2-sub.png`、`vf-3-home.png`）；最小化恢复后再点「节点」差异 30.87%（`.tools/vf-5-node2.png`）。
- 门禁四项：`scripts/check.ps1` 四项退出码 0（846 通过 / 0 失败 / 2 忽略）；`scripts/build-windows.ps1` 退出码 0，dist 与 zip 已更新。

## 文档

- `docs/decisions/0050-vendor-gpui-fast-windows-frame-schedule.md`
- `docs/technology/stack.md`（GPUI Kit 1.0.0 小节补「本地补丁」）
- `docs/architecture.md`（进程模型/所有权处补一句 Windows 帧调度的本地补丁）
- `CHANGELOG.md` Unreleased
