# 关掉主窗口只剩菜单栏时，内存占用降回打包时的水平

## 规划

**目标**

macOS 上关掉主窗口、只留菜单栏图标与测速时，程序的内存占用回到上一次打包（v0.2.0）的
水平，不再多出一倍多。

**现象（用户报告）**

关掉主窗口、只显示菜单栏图标和测速时，内存占用比上一次打包多了一倍多。

**基线对比（实测，隔离数据目录）**

隔离数据目录（复制真实 runtime.yaml / settings.yaml / subscriptions.sqlite3），静默启动
（silent-launch: true，等于没有主窗口），菜单栏测速开、状态浮窗开——与用户的场景一致：

| 构建 | phys_footprint | IOAccelerator（GPU 侧） | RSS |
|---|---|---|---|
| v0.2.0（dist/ClashHub.app，12-11 打包） | 34–35 MB | 11–12 MB | 78–80 MB |
| HEAD（12-13 的构建） | 46–47 MB | 23–24 MB | 74–81 MB |
| HEAD 去掉 cleanip 的两处调用 | 36 MB | 12 MB | 54–79 MB |

第三行是归因实验：只把 `src/main.rs` 里 `cleanip::start_watch` 与 `cleanip::refresh` 两行去掉，
其余不动，内存就回到 v0.2.0 的水平。**这轮回退是 cleanip 这个新特性带来的**，
不是核心、不是测速、不是浮窗。

装到本机之后（用户自己的数据目录、静默启动、浮窗与菜单栏测速都开着）：

| 构建 | phys_footprint | IOAccelerator（GPU 侧） | Malloc Small |
|---|---|---|---|
| 改前（12-12 打包，运行了 50 分钟） | 150 MB（峰值 354 MB） | 99 MB | 30 MB |
| 改后 | 37 MB（峰值 93 MB） | 13 MB | 11 MB |

**根因（读代码 + 分配实测 + 归因实验）**

cleanip 有两处「轮询」：

1. `cleanip::read_exit`：后台线程去问内核「出口变了吗」，主线程每 50 ms 用 `try_recv` 问一次
   有没有答案——**一秒二十次**，报告没回来之前一直在问。
2. `cleanip::refresh`：报告在后台线程读，主线程每 100 ms 问一次。

每一次轮询都是一次唤醒；唤醒之后框架就把窗口重画一遍（浮窗的刷新间隔是 14 ms，
本来就一直在重画），GPU 侧的表面越堆越多：IOAccelerator 从 12 MB 涨到 24 MB，
phys_footprint 跟着涨 12 MB。同时 UI 线程被拖慢：卡死监视器在 HEAD 里报了 8 次
（core_stats 的收样任务每次被堵 200 ms 到 2 s），去掉 cleanip 后只剩 2 次。

还有两处「每次都重新读一遍整份文件」：

3. `mihomo_controller::read_controller` 把 244 KB 的 runtime.yaml 读成一棵 YAML 值树
   （3.5 MB 以上的分配），后台观察每 30 秒读一次，读的都是同一个文件。
4. `mihomo_controller::parse_selections` 先把 148 KB 的 /proxies 回答读成一棵 JSON 值树，
   再 `inner.clone()` 克隆整棵树，再反序列化成带全部成员名与历史的表，最后只留 36 个分组的
   `now`，其余全丢。

**验收标准**

1. 关掉主窗口、只剩菜单栏图标与测速时，phys_footprint 回到 v0.2.0 的 35 MB 量级
   （上限 40 MB），GPU 侧（IOAccelerator）不再从 12 MB 涨到 24 MB。
2. 出口地址报告仍然跟着节点变：内核出口变了、或者报告超 30 分钟，报告仍会重读。
3. 报告仍然在程序启动时读一次；浮窗与面板仍能显示评分。
4. 菜单栏测速仍然每秒更新；浮窗仍然显示上下行速度。
5. 门禁四道全绿：`scripts/check.sh` 每道都打印退出码，全为 0。

## 影响的区域与模块

- 页面/区域 ID：面板（菜单栏面板）与状态浮窗是窗口，主窗口的 page.* 不变；
  本次不新增、不重命名任何区域 ID。
- 模块：
  - `src/features/cleanip/mod.rs`：等待答案的方式（不再轮询）。
  - `src/features/mihomo_controller/mod.rs`：只取分组当前成员的窄路；内核配置的解析结果缓存。
  - `src/features/core_stats/mod.rs`：不动（两条流的启停已经各自独立，线程在下一秒自己收工）。

## 风险

- 等答案而不是轮询：线程若不回话，任务会一直等着。原来的轮询在通道断开时也会退出，
  所以这里保留同样的处理：通道断了就把「正在读」放下。
- 窄路要认两种形状（`{"proxies":{...}}` 与直接一张表），也要认「不是表」时报错——
  这三点都用测试钉住，并与旧的宽路的结果逐字对比。
- 配置缓存按（路径、修改时间、长度）认文件：文件没动就用上一次的结果，动了就重读。
- 「出口变了」的判定看全部分组（含自动选择这类会自换成员的组）——这是既有问题，
  本轮不动判定语义，免得改了「出口变了」的行为。

## 步骤

1. cleanip：等待答案改成 oneshot 通道，不再每 50/100 ms 轮询。
2. mihomo_controller：加一条只读分组当前成员的窄路（不克隆整棵 JSON，不带 all/history）。
3. mihomo_controller：内核配置按文件时间戳缓存，30 秒一轮不再重新解析 YAML。
4. 补测试；跑 scripts/check.sh；更新 CHANGELOG、README、架构与界面地图。
5. 隔离数据目录实测改动前后的内存，给出对比。
