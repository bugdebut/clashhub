# 程序运行日志与日志自动轮转

## 目标

1. 程序自己有一份运行日志（启动、配置、内核启停、订阅更新、错误等），写在磁盘上。
2. 程序运行日志和 mihomo 日志都支持自动轮转：
   - 按日期轮转（跨天换一个文件）；
   - 按大小轮转（超过上限换一个文件）；
   - 可设置最多保留多少个日志文件（超出就删最旧的）。

## 验收标准

- 启动后 `<应用数据目录>/logs/yanet-clash.log` 里有程序运行日志，每行带时间、级别、来源和正文。
- mihomo 的输出写在 `<应用数据目录>/logs/mihomo.log`，由程序自己写入（不再让内核直接写文件），
  这样它和程序日志用同一套轮转。
- 程序配置页面（`page.settings`）多出「日志」一组配置：
  - 自动轮转（开关）；
  - 按日期轮转（开关）；
  - 按大小轮转（开关）；
  - 单个文件大小上限（MB）；
  - 最多保留的日志文件数量。
- 改动配置后立即生效（不需要重启程序）。
- 轮转后的旧文件按修改时间排序，超出数量上限的最旧文件被删除。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 现状

- mihomo 的输出由内核进程直接写进 `<应用数据目录>/core/mihomo.log`
  （`core_manager::process::start_managed` 把文件句柄交给子进程）。程序自己**没有**日志。
- 程序配置存在 `src/config/default.yaml` 的 `application:` 段，由
  `features/application_config::ApplicationSettings`（GPUI 全局）读写，页面在
  `src/pages/settings/application_settings.rs`。
- `page.logs` 目前是空状态页（`src/pages/logs.rs`），本次不实现查看器。

## 做法

### 日志模块

新增 `src/features/logging/`：

| 文件 | 职责 |
|---|---|
| `mod.rs` | 日志的公开入口：级别、写入函数、初始化、把内核输出接到日志 |
| `rotation.rs` | 轮转策略与纯逻辑：什么时候轮转、轮转文件叫什么、保留哪些文件 |
| `writer.rs` | 日志文件写入器：打开、追加、轮转、清理旧文件 |
| `datetime.rs` | 本地时间的日期与时间（用于按日期轮转和行首时间戳） |

不引入新的日志框架（`tracing`/`log` 等）：需要的能力很少，自己写可以少一个依赖，
也让「写日志」这件事留在 `features/` 里，不散到页面代码中。

### 写入方式

- 程序日志：`<应用数据目录>/logs/yanet-clash.log`。
- mihomo 日志：`<应用数据目录>/logs/mihomo.log`。
  启动内核时改成 `Stdio::piped()`，两个后台线程把 stdout / stderr 按行读出来写进日志文件。
  这样内核的输出也走同一套轮转，内核长时间运行时文件不会一直变大。
  代价是内核启动后立刻退出时，日志尾部要等写线程写完才读得到（等待 100 ms）。

### 轮转策略

```rust
pub struct RotationPolicy {
    pub enabled: bool,     // 是否轮转
    pub by_date: bool,     // 跨天轮转
    pub by_size: bool,     // 超限轮转
    pub max_size: u64,     // 单个文件上限（字节）
    pub max_files: usize,  // 最多保留的文件数量（含当前文件）
}
```

- 轮转文件命名：`<名字>.<YYYY-MM-DD>.log`（按日期）、`<名字>.<YYYY-MM-DD>.<HH-MM-SS>.log`（按大小）。
- 保留规则：当前文件算一个；其余轮转过的文件按修改时间从新到旧排，超出数量的最旧的删除。
- 日期用**本地时间**：跨天以本地零点为准。`libc::localtime_r`（仅 Unix）取本地时间，
  Windows 上退回 UTC（本次未在 Windows 上验证）。

### 配置项

`src/config/default.yaml` 的 `application:` 段新增：

```yaml
log-rotation: true
log-rotation-by-date: true
log-rotation-by-size: true
log-rotation-max-size: 5
log-rotation-max-files: 10
```

`ApplicationSettings` 增加读写的接口；大小上限夹在 1–1024 MB，文件数量夹在 1–100。

### 页面

`src/pages/settings/application_settings.rs` 增加「日志」设置组，五个配置项各一行，
和现有的订阅更新间隔一样用 `InputState` 存数字。改完立即写回配置，并更新日志模块里的策略。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/features/logging/` | 新增：日志写入与轮转 |
| `src/features/core_manager/process.rs` | 内核输出改为管道，写进日志模块 |
| `src/features/core_manager/mod.rs` | mihomo 日志路径改到 `logs/mihomo.log` |
| `src/features/application_config/mod.rs` | 新的配置项读写 |
| `src/pages/settings/application_settings.rs` | 「日志」设置组 |
| `src/main.rs` | 初始化日志模块 |

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.settings` | 多出「日志」设置组（五项配置） |
| （无） | 日志文件在窗口之外，不新增页面或区域 |

## 风险

- **mihomo 日志路径变了**：从 `core/mihomo.log` 改到 `logs/mihomo.log`。内核页面上读日志尾部
  的地方跟着改；旧的 `core/mihomo.log` 不再更新（不自动删除）。
- **改成管道后有丢行的可能**：内核写一行、内核立刻退出时，写线程可能还没读完管道。
  启动后立刻退出的路径会等 100 ms 再读日志尾部。
- **本地时间依赖 `libc`**：只在 Unix 上有；Windows 上按 UTC 轮转，跨天的时间和本地零点差几个小时。
- **日志里可能有敏感信息**：订阅地址带 token。写日志时不打印完整的订阅地址。
- 轮转策略改动后，旧的轮转文件不会被改名或合并，只是按新的数量上限清理。
