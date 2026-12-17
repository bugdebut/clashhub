# 关窗时归还内存，并清掉只属于窗口的缓存

> 后续（2026-12-15）：`memory::give_back()` 在 `mi_collect(true)` 之外补上 macOS 的
> `malloc_zone_pressure_relief(null, 0)`，并实测了关窗后的 footprint 降幅；见
> `docs/plans/dock-icon-and-memory-relief.md`。

## 目标

主窗口关闭后，程序的内存占用要真的降下来：分配器把空闲的页还给系统，只属于主窗口的缓存被清掉。

## 背景（实测）

用户运行的是已安装的 `/Applications/ClashHub.app`：

- 关窗前 footprint 165.3 MB → 250.7 MB，RSS 230 → 235 MB，峰值 343.8 MB。
- 关窗后连采 6 次：footprint 128.6 → 118.5 MB 稳定，RSS 241168 KB 一次没变。

结论：窗口状态确实释放了（footprint 降了），但 mimalloc 把释放的页留在自己的池里，所以 RSS 不降。

## 验收标准

1. 主窗口关闭后，分配器把空闲内存还给系统（RSS 明显下降）。
2. 只属于主窗口的缓存被清掉；面板与浮窗还要用的状态（`CleanIpState`、`StatsReader`）不动。
3. 重新打开主窗口后功能正常：图标选择器有图标集，检测页能重新检测。
4. 面板、浮窗、内核服务的行为不变。
5. 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test` 通过；`cargo clippy` 只剩 `dev` 上原有的两处未使用警告。

## 影响的区域与模块

- 页面/区域 ID：无 UI 变化，不涉及 `shell.*` / `page.*`。
- 模块：`src/tray.rs`（关窗回调）、`src/app.rs`（窗口级清理）、`src/memory.rs`（新）、`src/features/{icons,flags,exit_check,unlock_check}/mod.rs`、`src/main.rs`。

## 风险

- 关窗回调触发时，框架还没把窗口对象丢掉（`window_closed_observers` 在窗口从 `cx.windows` 移除之后、`Box<Window>` 析构之前调用），当场归还内存收不回窗口那部分 → 延后做。
- 图标集被清空后，选择器在重新打开主窗口前读到的是空集（不会崩，只显示地址）→ 打开主窗口时重新载入。
- `mi_collect` 不在 `libmimalloc-sys` 的默认接口里（`extended` 特性会多带一个 `cty`）→ 自己声明外部函数，链接时验证。
- 正在跑的检测被清掉结果后，答案会重新写回状态 → 只清结果，保留 `running` / `pending`。

## 步骤

1. 新增 `src/memory.rs`：声明 `mi_collect`，提供 `give_back()` 与延后归还的 `give_back_later()`；`src/main.rs` 声明模块。
2. 四个缓存模块各加一个「忘掉」入口：`icons::forget`、`flags::forget`、`exit_check::forget`、`unlock_check::forget`。
3. `src/app.rs` 加 `forget_window_caches(cx)`，与 `stop_window_readers` 并列。
4. `src/tray.rs` 的 `watch_window_closed`：停读取器 → 清窗口缓存 → 延后归还内存。
5. `tray::open_main_window_and` 打开新窗口前重新载入图标集。
6. 补测试、CHANGELOG、`docs/technology/stack.md` 的 mimalloc 使用范围。
