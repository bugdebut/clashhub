# IP 评分属于程序，不属于窗口

## 规划

**目标**

关掉主窗口以后，节点变了，IP 评分（cleanip.io 的报告）也要跟着更新。

**现象与根因**

现象：主窗口关着的时候，内核换了节点（自动选择的分组自己换 ✓、用户改了组成员 ✓、
订阅更新了 ✓），浮窗、菜单栏面板和状态栏上的 IP 评分还是老地址的那一份。

根因（读代码定位）：

1. `App::refresh_cleanip`（`src/app.rs`）把抓取任务存在 `App` 实体的 `_cleanip_task` 上 ——
   主窗口一关，实体被丢掉，任务随之结束，抓取再也回不来。
2. 全仓只有三处触发抓取：`app::build`（窗口打开时）、`enter_page(Page::Dashboard)`、
   概览页的刷新按钮 —— **节点变化没有任何触发点**。
3. `floating_window::refresh_report` 只在 `state.report.is_none()` 时抓一次 ——
   抓到之后就再也不更新。
4. `CleanIpState` 的注释本来就写着「It belongs to the program and not to a window」——
   报告是程序级的，读取却挂在窗口上。

**验收标准**

1. 主窗口关闭时，节点变了，IP 评分自动更新（浮窗、菜单栏面板、状态栏、概览页读的是同一份）。
2. 抓取任务属于程序：窗口开合都不影响它，程序退出它才结束。
3. 出口没变时不去打扰 cleanip.io；出口变了才重读；报告太旧了也重读一次。
4. 概览页的刷新按钮仍然能马上重读。
5. 四道门禁全绿 ✓。

## 改动

- `src/features/cleanip/mod.rs`：程序级的 `CleanIpReader`（任务宿主 ✓ + 记住的出口 ✓）、
  `refresh`（程序级读取 ✓）、`start_watch`（守望出口 ✓）、`read_exit` ✓、`exit_of` ✓、
  `needs_a_new_report` ✓；`CleanIpState` 记下报告读到的时刻 ✓。
- `src/app.rs`：`refresh_cleanip` 改为委托程序 ✓；改选组成员成功后立刻重读 ✓；
  删掉 `_cleanip_task` ✓。
- `src/floating_window/mod.rs`：`refresh_report` 改为委托程序 ✓；删掉自己的抓取任务 ✓。
- `src/main.rs`：程序启动时开守望 ✓ 并读一次报告 ✓。
- 测试：出口行的写法 ✓、要不要重读报告 ✓。

## 风险

- 守望任务每 30 秒问一次内核出口 ✓（本地请求 ✓），出口变了才去问 cleanip.io ✓。
- 报告比上次读的时候还旧 ✓，也重读一次 ✓（节点的地址会变 ✓，站点的分数也会变 ✓）。
- 抓取失败时旧报告留着 ✓，错误写在状态里 ✓，界面上的分数还是上一个 ✓。
