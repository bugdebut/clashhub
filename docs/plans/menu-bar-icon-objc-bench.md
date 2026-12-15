# 直接用 objc 设 NSStatusItem 的 NSImage：基准记录

## 目标

用户问：把菜单栏图标的图片换成**直接用 objc 设 NSStatusItem 的 NSImage**（不再走
`tray-icon` 的 RGBA→PNG→NSImage 往返）会不会更快、值不值得换；随后要三种路径对
**CPU、GPU、内存、能耗**的影响对比。

## 方法

临时基准：`src/tray_bench.rs` + `src/main.rs` 里的 `CLASHHUB_TRAY_BENCH` 开关，
release 构建（`cargo build --release --bin ClashHub`，2m28s），量完即删、不改源码。

三种路径：

- **A `tray-icon`（现状）**：`set_icon_templated(Icon::from_rgba(...))`，内部
  PNG 编码 → `NSData` → `NSImage::initWithData` → `setSize(22pt 等高)` →
  `setTemplate(true)` → `button.setImage` → `setImagePosition(ImageLeft)` →
  `TrayTarget.setFrame`。
- **B objc + PNG**：与 `tray-icon` 内部 `to_nsimage` 相同的步骤，但不经它的包装。
- **C objc + 原始 RGBA**：`NSBitmapImageRep` 拷贝 RGBA → `NSImage::initWithSize` +
  `addRepresentation` → `setTemplate(true)` → `button.setImage` +
  `setImagePosition(ImageLeft)`。

每次换的图都是 `menu_bar_speed::render` 画出的真模板图（32 px 高，四组速度文本轮换）。

### 第一轮：同进程时间对比（`compare`）

进程先建 `NSApplication`（`Accessory` 策略），三种路径各自建一个真实状态栏项
（`tray-icon` 的 `TrayIconBuilder`，或 `NSStatusBar::systemStatusBar().statusItemWithLength(-1)`），
用完即移除。每路 8 轮，每轮先「空跑 1 秒」再「换一次图 + 跑 1 秒」，读
`CLOCK_PROCESS_CPUTIME_ID`；净开销 = 换图那秒 − 空跑那秒。每路跑两轮（pass 0/1）。

### 第二轮：单进程资源（`single`）

每路独立进程：建项、先画第一张图、空跑 2 秒，然后按 1 Hz 换图 N 次，前后用
`proc_pid_rusage` 读：

- **RUSAGE_INFO_V6**（系统头文件 `<sys/resource.h>` 的 `rusage_info_v6`，libc 0.2
  只到 V4，结构按头文件在基准里手写，大小 464 字节已断言）：`ri_phys_footprint`、
  `ri_lifetime_max_phys_footprint`、`ri_instructions`、`ri_cycles`、
  `ri_energy_nj` / `ri_penergy_nj`（纳焦，整个进程能耗 / P 核部分）。
- V4 的 `ri_billed_energy` 在普通进程里恒为 0（C 校准程序实测），弃用。
- 能耗字段校准（独立 C 程序）：单核满载 5 秒 = 16.6 J（3.32 W）；纯睡 5 秒 = 3.9 mJ。
- 内存另用外部 `vmmap --summary` / `footprint -p` 取一次（Malloc Small、
  IOAccelerator、CoreAnimation）；GPU 用 `ioreg -r -d 1 -c IOAccelerator` 的
  `PerformanceStatistics`（系统级 Device/Renderer Utilization %）与 `top` 的
  power 列交叉看。

## 实测（2026-12-15，本机 macOS 27.2.1 arm64 / Apple M4）

### CPU（每更新一次，ms）

| 路径 | 调用本身（含 render，4 次样本） | 含 AppKit 延后重绘，对比模式净开销（4 样本：均值 / 范围） | 单进程 1 Hz 总计（每次） |
|---|---|---|---|
| A `tray-icon` | 1.407–1.995（均 **1.75**） | **8.14** / 6.85–9.23 | 7.36（40 次） |
| B objc + PNG | 1.296–1.586（均 **1.45**） | **7.89** / 7.29–8.52 | 8.33（40 次）、8.17（100 次） |
| C objc + 原始 RGBA | 0.883–1.006（均 **0.92**） | **6.82** / 6.27–7.55 | 7.68（40 次）、7.95（100 次）、6.86（100 次 + 池） |

第一轮单独两遍的净开销：A 8.04、8.42；B 7.29、7.59；C 7.10、6.27（与 8.3 ms 旧值对得上）。
不跑 runloop 的微基准（200 次平均）：`menu_bar_speed::render` 0.086–0.112 ms、
PNG 编码 0.065–0.081 ms、`NSImage::initWithData`（PNG）0.044–0.048 ms、
`NSBitmapImageRep` + `NSImage`（原始 RGBA）0.003 ms。

- **同步调用本身**的排序稳定：A（1.75）> B（1.45）> C（0.92），C 约是 A 的一半。
- **总计**都在 6–9 ms：5–7 ms 是 AppKit 自己的重排、重画、CA 提交与菜单栏快照；
  路径间差约 1 ms（A 最高、C 最低），部分被系统每次的波动盖住。

### GPU

- 三条路径走同一条渲染链：同一张位图 → `NSImage` → `NSStatusBarButton` →
  CoreAnimation → WindowServer 合成；应用进程内**没有**为状态栏项创建 Metal / OpenGL 上下文。
- `vmmap --summary`（更新 40 次时采样）：IOAccelerator 映射 idle 1280K、A 1328K、
  B 960K、C 800K（约 1 MB 内的分配差异），IOAccelerator (graphics) 都是 80K/16K，
  CoreAnimation 都是 48K，都没有 IOSurface 行。
- 系统级 `ioreg` GPU 利用率：四组期间 Device Utilization 18–26%、Renderer 17–25%，
  看不出随路径变化的规律（被显示与合成器的常态占用主导；本机没有免密的分进程
  GPU 时间接口，`powermetrics` 需要 root）。
- 结论：**GPU 影响三者相同**。

### 内存

外部 `vmmap --summary`（更新 40 次时）：Malloc Small idle 4704K、A 5392K、B 5392K、C 5632K。

单进程 footprint（预热后起始 → 结束 / 峰值）：

| 路径 | 起始 | 40 次后 / 峰值 | 100 次后 / 峰值 |
|---|---|---|---|
| idle（不换图） | 10.14 MB | 10.08 / 10.16 MB | — |
| A `tray-icon` | 10.16 MB | 10.47 / 10.52 MB | — |
| B objc + PNG | 9.72 MB | 10.11 / 10.16 MB | 10.44 / 10.49 MB（起始 9.62；前 50 +0.49，后 50 +0.33，趋平） |
| C objc + 原始 RGBA | 9.60 MB | 11.08 / 11.13 MB | 13.14 / 13.19 MB（起始 9.63，**线性 +约 34 KB/次**） |
| C + 每次更新一层 `objc2::rc::autoreleasepool` | 9.49 MB | — | **9.77** / 9.81 MB（起始 9.49，平） |

- 稳态都在 10 MB 上下约 1 MB，A / B 不增长；C 在不排自动释放池的手动 runloop 基准里
  线性累积（每更新一次的 AppKit autoreleased 对象没人排），套一层池后 100 次只 +0.28 MB。
  真实 GPUI 主循环是否每轮排池没有在应用里验；将来若采用 C，必须确认这一点，或在
  每次更新外包 `autoreleasepool`。
- 每次更新的临时分配都很小（C 一张 8 KB 位图、A/B 约 1–2 KB PNG），对约 10 MB 的
  常驻量无实质差别。

### 能耗（`ri_energy_nj`，mJ）

| 路径 | 对比模式净能耗/次（两轮） | 单进程 40 次总计（每次） | 单进程 100 次总计（每次） |
|---|---|---|---|
| idle（40 秒空跑） | — | 1.06 mJ（26 µJ/秒） | — |
| A `tray-icon` | 2.04、2.92 mJ | 127.5 mJ（**3.19**） | — |
| B objc + PNG | 1.69、2.01 mJ | 76.5 mJ（**1.91**） | 208.3 mJ（**2.08**，P 核部分 65.0） |
| C objc + 原始 RGBA | 2.53、1.97 mJ | 62.9 mJ（**1.57**） | 160.7 mJ（**1.61**，P 核 7.6）；加池 228.4 mJ（2.28，P 核 124.2） |

- 每次更新净能耗大体 **1.5–3.2 mJ**；单进程总计的差异主要来自调度核不同
  （`penergy` 占比在 6% 与 75% 之间摆动：E 核约 0.2–0.25 W/CPU 秒，P 核满载 3.3 W），
  同路径重复跑都能差一倍以上，**路径之间的真实差别（约 0.2–0.5 mJ/次）被噪声盖住**。
- 量级参考：就算 1 Hz 不停重画，2 mJ × 86400 ≈ 173 J/天 ≈ 0.05 Wh/天；换路径省下的
  那部分约十几 J/天，不可感。实际版本还有熄屏不画、1 KB/s 以下不画、文字没变不画，
  绝大多数时间 0 次重画。

## 结论

| 维度 | A `tray-icon`（现状） | B objc + PNG | C objc + 原始 RGBA |
|---|---|---|---|
| CPU / 次 | 调用 1.75 ms + AppKit ≈ 6.4 ms = 8.1 ms | 1.45 + 6.4 = 7.9 ms | 0.92 + 5.9 = 6.8 ms |
| GPU | 同一条 AppKit/CA 合成链，应用侧映射约 1 MB，相同 | 同左 | 同左 |
| 内存 | ≈10 MB 稳态，不涨 | ≈10 MB 稳态，不涨 | ≈10 MB（需每轮排 autorelease pool，否则基准里线性涨 34 KB/次） |
| 能耗 / 次 | ≈2–3 mJ | ≈2 mJ | ≈1.6–2.3 mJ（差异在噪声内） |

- **大头在 AppKit 自己的重绘**（约 6 ms、能耗与 wakeup 也来自这里），三种路径一样，
  图片怎么造都省不掉；绕开 `tray-icon` 与 PNG 只在调用本身省 0.9–1.5 ms，
  对 GPU、内存、能耗没有可见收益。
- `tray-icon 0.26` 公开了 `ns_status_item()`，理论上能保留它的菜单/点击、只把 NSImage
  直接设到 button 上；但它的点击转发子视图 `TrayTarget` 的尺寸靠私有
  `update_dimensions()` 跟着 button 走 —— 绕过后图标变宽时点击区会停在旧尺寸。
  自己接管整个 `NSStatusItem` 则要重做菜单、左右键、悬停高亮与面板定位。
- 结论：**不替换**。收益（约 1 ms/次，且只在重画时付）换不来这些耦合与 C 的内存排池风险。

## 验证情况

- 基准只用临时模块与开关，结束后已 `git checkout -- src/main.rs` 并删除
  `src/tray_bench.rs`，工作区干净、业务源码零改动（即 `b59b704` 的门禁结果不变：
  fmt / check / test 827 通过 / clippy 四道退出码 0）。
- 临时模块编译检查与 release 构建均通过；各基准进程正常退出（EXIT=0）。
- 校准程序（/tmp 下 C 文件，已删）实测 `ri_energy_nj` 量级（16.6 J / 5 s 满载）。
- release 可执行文件已按撤回后的源码重建（不带基准开关）。
