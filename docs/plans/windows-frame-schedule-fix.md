# 主窗口点击后画面不刷新（帧调度卡死）：规划

## 要解决的问题

用户反馈打开 release 包后「根本不能操作」；之后补充关键现象：**点击菜单后页面没有立刻变化，把窗口最小化再恢复后页面才变成点击的那一页**。

隔离数据目录 + release 包实测（真实 `SendInput` 点击侧栏「节点」，全屏 `CopyFromScreen` 抓客户端区）：

- 点击后 1 秒抓屏与点击前**逐像素相同（差异 0%）**；
- 随后最小化再恢复，抓屏与点击后抓屏差异 **29.33%**，画面已是「节点」页且侧栏高亮在「节点」。

说明点击事件本身已被窗口和 GPUI 处理（页面状态已切换），只是窗口不再重绘/呈现新帧。之前我们用 `PrintWindow(..., PW_RENDERFULLCONTENT)` 截图能看到新页面，把它误判为「输入正常」；全屏抓屏才复现用户看到的现象。

## 根因定位

- 帧调度在 `gpui-fast-windows 0.1.23`：`fast/frame_schedule.rs` 的 `FrameRequest { pending, wake }` 只有在 `pending` 从 false→true 时才唤醒 VSync 线程；`platform.rs` 中 VSync 线程被唤醒后遍历窗口，若 `is_window_presentable(hwnd)` 为 false（隐藏 / 最小化 / DWM cloaked）就 `frame_signal.take(); continue`，**没有取走** `fast_frame_request`。
- 窗口创建顺序（`windows` `open_window`）：`CreateWindowExW` 创建隐藏窗口 → 注册跟踪并 `FrameRequest::start()`（pending=true，立刻唤醒 VSync 线程）→ 稍后由异步任务 `show_initially()` 才 `ShowWindow`。VSync 线程先醒、窗口尚未显示 → 判定不可呈现而跳过，`pending` 永远停在 true；此后所有 `schedule_frame()/request()` 都因为 `pending` 已是 true 而不再唤醒线程 → 不再 `RedrawWindow(RDW_INVALIDATE)` → 不再有 `WM_PAINT` → 画面停住，只有系统强制重绘（最小化恢复、显示分辨率/DPI 变化、遮挡等）才画一帧。
- 这解释了所有观察：点击/键盘/滚轮/文本输入都被正常处理但看不到变化；最小化恢复后页面「变了」；图表也只停在某次原生重绘的时刻；release 包启动快更稳定地落入这个竞态（此前用 PrintWindow 验证被掩盖）。

## 范围

- **做**：
  - 把 `gpui-fast-windows 0.1.23` 源码复制到仓库 `vendor/gpui-fast-windows`，在根 `Cargo.toml` 用 `[patch.crates-io]` 指向它（版本号保持 0.1.23，不新增 crate、不改 `gpui-kit` 版本与特性）。
  - 修改 `vendor/gpui-fast-windows/src/platform.rs` VSync 线程窗口循环：先 `take_request` 取走本窗口的帧请求，再按 `presentable` 决定丢弃还是 `RedrawWindow`，保证不可呈现时也不会把 `pending` 留在 true。
  - 新增 ADR 0050；更新 `docs/technology/stack.md`、`docs/architecture.md`、`CHANGELOG.md`。
- **不做**：不改业务页面与状态逻辑、不改 DPI/坐标换算、不升级 `gpui-kit`（crates.io 上 `gpui-fast-windows` 最新仍为 0.1.23）、不改评分/额度/缓存策略、不提交/推送。

## 受影响页面 / 区域 ID

- 没有页面内容或导航变化；受影响的是主窗口外壳 `shell.root` 的帧调度行为，`docs/ui-map.md` 的页面/区域定义无需修改。

## 验收标准

1. 隔离数据目录启动新的 release 包，真实点击侧栏「节点」后**不最小化**，全屏抓屏与点击前差异 > 1%，画面显示节点页、侧栏高亮在「节点」。
2. 连续再点击「订阅」「首页」，每次点击后画面立即更新。
3. 最小化再恢复后再点击，画面仍立即更新。
4. 门禁 `scripts/check.ps1` 四项退出码全为 0；`cargo tree -i gpui-fast-windows` 只有一份 0.1.23（来自本地 patch）。
5. 重新构建 release 产物（`scripts/build-windows.ps1` 退出码 0）并用新产物完成 1–3；文档与 CHANGELOG 更新。
