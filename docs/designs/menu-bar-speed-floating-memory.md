# 设计：启用了菜单栏测速与浮窗时的内存占用

## 变更点

- `src/main.rs`：启动期去掉 `features::icons::init(cx)`，换成一句注释说明图标集随主窗口打开/关闭。
- 没有别的产品代码改动：关窗清理（`stop_window_readers`、`forget_window_caches`、`memory::give_back_later`）
  是已有实现；菜单栏测速（1 秒）与浮窗（原生 NSPanel/CALayer，每秒写一次数字）不变。

## 组件边界与状态归属

| 模块 | 负责 | 本轮 |
|---|---|---|
| `features/icons` | `IconSet`（图标目录）与画好的 SVG 缓存 | 只在主窗口使用时存在 |
| `tray::open_main_window_and` | 开主窗口前调 `icons::init(cx)` | 不变（这一处已经是唯一的读入口） |
| `app::forget_window_caches` | 关窗时清图标集、国旗、两种检测结果 | 不变 |
| `main.rs` | 程序启动期的全局初始化 | 不再在启动期读图标集 |

`IconSet` 的读者只有主窗口的图标选择器（`pages/components/icon_picker.rs`，用 `cx.global::<IconSet>()`）；
面板、浮窗、菜单栏图标都不读它。页面渲染测试（`pages/render_tests.rs`）自己调 `icons::init`，不依赖启动期。

## 数据流

```
静默启动（无主窗口）
  main.rs：不读 IconSet；浮窗、菜单栏测速、ipok、内核统计照旧初始化

点菜单栏图标打开主窗口
  tray::open_main_window_and
    → features::icons::init(cx)      从磁盘缓存/内置 JSON 读入
    → open_window(...)               页面与图标选择器可读

关闭主窗口
  tray::watch_window_closed
    → stop_window_readers / sync_core_stats
    → forget_window_caches           IconSet 置空、画好的 SVG/国旗/检测结果清掉
    → memory::give_back_later        mi_collect(true) 延后两次
```

## 错误与空状态

- 图标集没读之前 `IconSet` 这个全局都不存在，但主窗口不存在时没有任何代码读它；主窗口打开前
  `open_main_window_and` 一定先读。关窗后 `forget` 把它置成空集（不是移除），仍读到空集的选择器不会崩。
- 图标 JSON 坏了 / 缓存读不到：沿用 `load()` 的降级（退回内置/空集），行为不变。

## 测试策略

- 既有测试覆盖：`window_caches_tests::closing_the_window_forgets_what_only_the_window_shows`（关窗清空
  图标集与画片）、`every_icon_the_program_uses_can_be_loaded`、`pages::render_tests`（含图标选择器所在
  页面与 `the_sidebar_lists_the_pages`）、`tray::tests::the_icon_follows_every_sample`（每秒测速）。
- 门禁：`scripts/check.sh` 四道。
- 实测：重装 release 后静默启动、带流量采样 `footprint` 与 `vmmap --summary`（结果写在计划文档里）。
- 框架残留（关主窗口后的 GPU 堆）在这个环境无法用应用层测试覆盖，只能记录归因实验。
