# 只开菜单栏测速时的能耗：规划

## 目标

「主窗口关着、浮窗关着、只开菜单栏测速」时的常驻能耗降下来。

用户报的现象：这种状态下 12 小时能耗影响仍然很大，以前的版本能低到 0.几。

## 实测（2026-12-13，本机）

**现状**：用户实例（0.3.0）`ps -o time` 60 秒差 0.5 秒 → 约 **0.83% 单核 CPU 持续**；
`top` 报 POWER 1.0、IDLEW 约 2744。此时主窗口、浮窗都关着，只有菜单栏测速开着。

**单次重画的成本**：写一个临时测量程序（`examples/tray_paint_bench.rs`），
自己建一个状态栏项，交替跑「每秒换一次图片」与「完全不换」，程序自己读
`CLOCK_PROCESS_CPUTIME_ID`：

| 段 | 有重画 | 无重画 |
|---|---|---|
| CPU / 20 秒 | 428.9、414.2、407.2、372.5 ms | 249.0、246.5、249.5、262.6 ms |

每段 19 次重画 → **换一次图片约 8.3 ms**。这个程序里没有任何文字绘制，
只把一个全零的 56×32 缓冲交给 `tray-icon`，所以这 8.3 ms 是「换一次状态栏图片」
这个动作本身的固定开销。8.3 ms × 每秒一次 ≈ 0.83%，**与用户实例的全部 CPU 对得上**。

**开销花在哪**（`sample 30s` 主线程非阻塞的采样点）：
`NSPerformVisuallyAtomicChange`、`NSISEngine withBehaviors:`、
`_updateConstraintsForSubtreeIfNeeded`（Auto Layout 整棵子树重解）、
`NSImage drawInRect:`、`NSButtonAppearanceBasedVisualProvider drawInterior`（重绘）、
`CA::Transaction::commit`、`CABackingStoreUpdate_`（合成）、
`-[NSStatusItem _redrawReplicantSnapshot:sourceView:]`、`FBSScene _updateClientSettings:`
（把新快照同步给菜单栏）。另外 `ImageIO` 的 `PNGReadPlugin::decodeImageImp` 来自
`tray-icon` 的 `to_nsimage()`：它每次都把 RGBA **编码成 PNG** 再让 ImageIO 解回来。

**频率：文本几乎每秒都在变**。直接订阅内核的 `/traffic`（unix socket）60 秒，
61 个样本里**原始字节变了 59 次、格式化后的文本变了 58 次**——空闲时也有
`158B`/`139B` 这种心跳抖动。所以「格式化文本没变就不画」只值 2%，
不是这一轮的主要杠杆。

**位图尺寸不是杠杆**：56×32 与 128×128 的重画成本相同（0.86 s vs 0.85 s / 38 秒），
512×512 才明显变贵（+0.37 s，那是纹理上传）。小图标上没有「画小一点更省」的空间。

**屏幕有大段时间是关着的**：`pmset -g log` 显示最近 12 小时里屏幕关了约 5.9 小时
（09:40–11:26、11:26–13:12、16:28–18:00、18:10–19:01），约 50%。这段时间菜单栏
根本不可见，程序仍每秒重画一次。

## 结论

成本 = **每次更新的固定开销 × 更新次数**。把每次画得更便宜（更快的绘制、
换掉 PNG 往返）最多省掉 8.3 ms 里的一小部分；唯一有效的杠杆是**减少更新次数**。

## 改动

1. **屏幕关着就不画**：新增 `src/screen.rs`，macOS 用 `CGDisplayIsAsleep`
   （`#[link(name = "CoreGraphics", kind = "framework")]`，与仓库里
   `features/system_proxy/watch.rs` 写法一致），其他平台返回「醒着」。
   `tray::paint_the_speed` 开头判定，关着就直接返回。状态翻转时写一行日志。
2. **刷新的上限**：`TrayTarget` 记 `last_paint`，距上次不足 `SPEED_INTERVAL`
   就不画。取值 2 秒（用户拍板，见下面的决定记录）。
2b. **低于 1 KB/s 一律显示 `0B`**（用户拍板）：空闲时那几百字节是心跳，
   数字没人读，而每换一次图片要 8.3 毫秒。空闲时两行字因此恒定，
   一次都不用重画。
3. **文本没变就不画**：`TrayTarget.painted` 从原始字节 `(u64, u64)` 改成
   格式化后的两行 `(String, String)`，避免 1.24M→1.26M 这种显示不变的重画。

**不动的**：流量仍每秒读（`/traffic` 的 1 Hz 流不停止）。实测样本搬运的开销
淹没在 8.3 ms 的误差里；停掉它还会让唤醒后显示滞后、要重连，
换不来可见收益。

## 验收标准

1. 屏幕关着时一次都不画；屏幕亮着时照常更新。
2. 亮屏且空闲时，重画次数不超过每分钟 30 次（现在约 59 次）。
3. 数值语义除「低于 1 KB/s 显示 `0B`」这一条外不变：同一时刻显示的仍是那一秒的
   上下行速度，只是最多晚 2 秒。
4. 实测 CPU：亮屏时从 0.83% 降到 0.4% 上下，屏幕关着的时段接近 0。
5. 门禁四道全 0（`scripts/check.sh`，各自打印退出码）。
6. Windows 门禁不因新模块报死代码。

## 影响的区域与模块

- 页面/区域 ID：无。菜单栏图标不在 `docs/ui-map.md` 的区域表里（和浮窗一样
  是独立的顶层项），窗口内容一个字都不改。
- 模块：`src/tray.rs`、`src/menu_bar_speed.rs`、`src/screen.rs`（新增）、
  `src/features/core_stats/mod.rs`（只在需要时跟进）。

## 风险

- `CGDisplayIsAsleep` 只在亮屏时验证过（返回 0）。误判成「关着」会让菜单栏
  测速冻住；所以取不到状态时一律当作醒着，并在状态翻转时写日志，装到本机后
  用日志核对。
- 2 秒上限会让数字刷新变慢（用户没要求过这个手感变化，所以要拍板）。
- 读屏状态要在 macOS 上调用框架；其他平台必须返回「醒着」，否则 Windows 上
  菜单栏测速会一直不画。

## 验证情况

- 门禁四道全 0：`scripts/check.sh` ✓（fmt 0 ✓、check 0 ✓、test 781 passed 0 ✓、clippy 0 ✓）。
  新增的两个测试：`tray::tests::the_icon_is_drawn_again_only_when_the_lines_changed` ✓、
  `screen::tests::the_question_has_an_answer` ✓。
- 临时测量程序量完之后已经删掉（不进仓库）✓。
- **装到本机实测**（原子替换二进制、重签、重启；内核服务没动 ✓）：
  - 换之前：60 秒 0.55 秒 CPU（0.92%）、`top` POWER 1.0、IDLEW 约 2744。
  - 换之后（亮屏）：90 秒 0.37 秒（0.41%）、120 秒 0.64 秒（0.53%）、
    `top` POWER **0.5**、IDLEW **285**。
  - CPU 没有变成 0 ✓：说明图标仍在按 0.5 Hz 更新，没有被冻住（如果画不出来，
    `render` 会每帧失败、重试，CPU 会保持原样而不是减半）。
- **未验证**：屏幕关着那一条。判定在亮屏时确认返回「亮着」✓（`CGDisplayIsAsleep` 给 0 ✓，
  另外单独写了 C 程序验证过这个调用本身可用 ✓）；熄屏那一支要等屏幕真的关掉，
  再看日志里的「屏幕关着，菜单栏测速先不画」✓ 与那段时间的 CPU。
- 抹平之后又量了一次（装上 sha `fc9292d1…`）：120 秒 0.49 秒 CPU（**0.41%**）、
  `top` POWER 0.4、IDLEW 153。把内核 `/traffic` 的 120 个样本按新逻辑逐条推演：
  两行都低于 1 KB/s 的有 58 个 ✓，但中间夹着出网的突发 ✓，**按现在的逻辑画 44 次**
  （平均 2.7 秒一次 ✓），不抹平是 47 次 ✓ —— 抹平只值 6% ✓，让画面安静 ✓，
  省电主要来自熄屏与 2 秒上限 ✓。
- 采样（30 秒）复核：画图链路仍在 ✓（`NSPerformVisuallyAtomicChange` 26 ✓、
  `_redrawReplicantSnapshot` 6 ✓、`CABackingStoreUpdate_` 5 ✓），
  与「每 2.7 秒画一次」对得上 ✓，没有变成一次都不画 ✓。
- **没验的部分**：菜单栏图标长什么样没亲眼看过（这台机器没有屏幕录制权限，
  `screencapture` 取不到画面），数字是否在跳只能从 CPU 反推。
- 2 秒这个上限是用户拍的（见决定记录），改 `tray.rs` 里的 `SPEED_INTERVAL`
  一个常量就能变。

## 决定记录（2026-12-13，用户拍板）

- 刷新上限：**2 秒**（不是 3 秒，也不回到 1 秒）。
- 低于 1 KB/s：**一律显示 `0B`**。知道代价：显示的字节数在 1 KB/s 以下不再精确，
  换来空闲时几乎零重画。
