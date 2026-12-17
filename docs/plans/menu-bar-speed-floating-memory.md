# 启用了菜单栏测速与浮窗时的内存占用

## 规划

**目标**

macOS 上开着菜单栏测速与状态浮窗时，ClashHub 常驻内存低且稳定：日常只留菜单栏图标与浮窗时回到 30 MB 量级；主窗口开过再关掉后，也回到同一量级，不留下上百兆。

**现象（用户报告）**

启用菜单栏测速和浮窗时内存占用偏高（Activity Monitor 里可见上百兆）。

**基线（本机实测，release，12-14/12-15 凌晨）**

| 场景 | phys_footprint | 主要占用 |
|---|---|---|
| 菜单栏测速关、浮窗关、无主窗口 | 25 MB | IOAccelerator 8.9 MB，Malloc Small 8.7 MB |
| 菜单栏测速开、浮窗开、无主窗口（带持续流量，亮屏 10 分钟） | 28–33 MB，无单调上涨 | IOAccelerator 11–15 MB 恒定 |
| 再打开主窗口（1536×1103 / 1409，2x） | 145–235 MB | IOSurface 66–100 MB（CAMetalLayer 3 个 drawable，每个约 27–34 MB），IOAccelerator 21–46 MB，Malloc Small 17–20 MB |
| 关掉主窗口（单次） | 60–67 MB | IOAccelerator 约 20 MB，Malloc Small 19 MB，堆比 9 MB 基线多约 6.5 MB |
| 反复开关主窗口（关窗态采） | IOAccelerator 20→25→30→36 MB（4 轮） | Metal 驱动私有共享堆（128 MB 预留区）dirty 32→37 MB |

上一版（0.4.0 85ae7f2）的进程跑了 15 小时后为 131 MB、IOAccelerator 86 MB；日志里
`[gpui::window] Accessibility activated` 出现 4 次（14:03、20:19、20:39、23:57，均紧跟
`[subscription] 自动更新已启动`），对应主窗口被打开过的时刻。高内存只出现在主窗口打开过之后；
两开关本身只多 4–8 MB，每秒重画路径不泄漏（10 分钟窗口内有界）。

**验收标准**

1. 只留菜单栏测速 + 浮窗（无主窗口）时 phys_footprint 维持在 30 MB 量级（上限 40 MB）。
2. 主窗口打开再关闭后，phys_footprint 回落到 40 MB 以内；IOSurface / IOAccelerator 回到关窗前的量级。
3. 反复打开、关闭主窗口不累积（每轮关窗后回到同一水平）。
4. 浮窗的上下行速度、评分、菜单栏测速仍每秒刷新；主窗口页面功能不变。
5. `scripts/check.sh` 四道门禁全绿，退出码如实报告。

**影响的区域与模块**

- 页面/区域 ID：不新增、不重命名；主窗口（page.*）、浮窗、菜单栏测速与面板都保持原样。
- 模块：
  - `src/main.rs`：启动期初始化（这次改的地方，见设计）。
  - `src/tray.rs`：主窗口的关闭路径（`watch_window_closed`）与打开路径（`open_main_window_and`）。
  - `src/app.rs`：`forget_window_caches`、`sync_core_stats`、窗口观察者。
  - `src/memory.rs`：把内存还给系统的时机。
- 设计：`docs/designs/menu-bar-speed-floating-memory.md`。

**风险**

- 关窗后的清理若太激进，重新开窗时页面要重新读图标集等（现状已经是如此，代价可接受）。
- 不能靠降刷新频率省内存：菜单栏测速与浮窗每秒刷新是用户已拍板的。
- 诊断用的临时改动（自动开关窗）不进入提交。

**步骤**

1. 用临时诊断代码程序化地开关主窗口，测关窗后的 phys_footprint 与 GPU 表面是否回落。
2. 定位是什么让窗口的 GPU 表面 / 堆内存留了下来（读代码 + 归因实验）。
3. 改在根因处；补测试；跑 `scripts/check.sh`。
4. 重装并复测：单次开关窗、反复开关窗、只留浮窗与菜单栏测速 10 分钟。
5. 更新 CHANGELOG、README/架构/界面地图（如有影响）。

## 结果（2026-12-15，macOS arm64，rustc 1.100.1）

**改了什么**

- `src/main.rs` 启动期不再调 `features::icons::init(cx)`：图标集（4 个内置 JSON，309 KB，解析成
  `IconSet` 与 `by_url` 表）只有主窗口的图标选择器用，而 `tray::open_main_window_and` 本来就会在开窗前
  读一次；原来不静默启动时一次启动要解析两遍，静默常驻时则一直持有一份没人看的表。现在只在主窗口打开时
  读、关窗时由 `forget_window_caches` 清空。菜单栏图标、浮窗、面板都不读 `IconSet`。
- 其余「关窗清理」沿用已有实现（`stop_window_readers`、`forget_window_caches`、`memory::give_back_later`），
  本轮没有新的清理代码可加。

**没有达成的那两条（2、3），以及原因**

- 偏离根因在框架：GPUI 的窗口与 Metal 层的资源归 gpui-fast 管。归因实验：反复开关 GPUI 的**小面板**
  （`panel::toggle`，与本应用页面无关的内容）也留约 10 MB 残留、每轮约 +1 MB，说明这是进程级框架缓存 +
  GPU 堆，而不是本应用某个状态没放掉。
- 已排除：`METAL_TEXTURES` 动态纹理（本应用未用）、`InstanceBufferPool`（池化复用，非线性增长）、
  profiler journal（有界 4 MB 环）、挂在 `TrayTarget.bounds_observer` 的 `Subscription`（只持 Rc 集合，
  不持窗口）、窗口对象本身（`wins.swift` 确认主窗口数 0，NSWindow 已查不到）；`MacWindow` 的 Drop 已清理
  无障碍环；`leaks` 只报零星 AppKit/字体小对象；`Malloc Small` 跨轮稳定（不随轮次增长，本应用侧没有泄漏）。
- gpui-fast 没有公开的清缓存 API（只有 `clear_globals` / `clear_key_bindings`），也没有 `hide_window`；
  已读 gpui-fast 0.1.22 → 0.1.23（gpui-kit 1.0.0 带的那版）的差异，`metal_atlas`、`metal_renderer`、
  `tile_cache`、`window.rs` 都没有释放窗口 GPU 堆的改动。不改 crates.io 依赖、不在界面层硬来
  （关闭即重启进程、保留隐藏窗口）的前提下，应用层无法把这块还回去。

**实测（改后，gpui-kit 1.0.0 + 上面这一处改动，静默启动、浮窗与菜单栏测速开）**

| 时刻 | phys_footprint | Malloc Small | IOAccelerator |
|---|---|---|---|
| 启动后 8 秒 | 26 MB | 8224 KB | 10 MB |
| 启动后 38 秒 | 25 MB | 8352 KB | 10 MB |
| 带 45 秒流量后 | 27 MB | 8544 KB | 11 MB |

改动前（1.0.0，仍带启动期图标集）：8 秒 31 MB / 38 秒 26 MB / 60 秒流量后 27 MB。量级一致、略低
（差的 1 MB 上下在采样噪声范围内）；确定的收益是启动不再解析两遍、后台不常驻图标表。

**验收对照**

1. 达成：无主窗口 25–27 MB（上限 40 MB）。
2. 未达成：关窗后 55–67 MB（目标 40 MB 以内）；IOSurface 随窗口关掉确实释放了，留下的是 IOAccelerator
   （Metal 驱动私有堆）与框架持有的小对象。
3. 未达成：反复开关每轮约 +5 MB 的 GPU 堆来自框架，本应用侧 `Malloc Small` 稳定、无累积泄漏；
   诊断用的临时开关窗补丁已全部回滚（`git checkout -- src/main.rs src/tray.rs`）。
4. 达成：菜单栏测速与浮窗仍每秒刷新（`the_icon_follows_every_sample` 断言 `SPEED_INTERVAL = 1s`），
   浮窗实测 `layer=21 bounds=128x46`。
5. 达成：`scripts/check.sh` 四道退出码都是 0，**824 通过 / 0 失败 / 2 忽略**。

**未验证**

- gpui-kit 1.0.0 下没有重新做「主窗口开→关→残留」的复测（需要再加临时诊断补丁构建一轮）；上面的残留
  数字来自 0.13.0 的同机实测，1.0.0 只复测了后台基线（上表）。
- 主窗口页面目视未运行（本机没有屏幕录制/辅助功能权限）。
- 内核服务进程（pid 44193）全程未动。
