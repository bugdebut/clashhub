# 设计：内核进程控制与运行时配置查看

对应计划：`docs/plans/core-process-control.md`。

## 1. 模块边界

```
pages/settings/core.rs          展示版本、运行状态、启停重启按钮、查看运行时配置按钮
        │ (app_entity 调用 App 方法，不直接操作进程)
        ▼
app.rs                          持有 CoreProcess 状态与后台任务，串行化启停操作
        │
        ▼
features/core_manager/process.rs    纯进程控制：spawn、stop、PID 文件、身份校验（无 UI）
features/core_manager/mod.rs        版本读取（已有）、路径（已有）
features/runtime_config/            生成 runtime.yaml（已有，启动前调用）
features/application_config/        读取 core-auto-start 开关（新增 getter）
```

依赖方向：`pages → app → features`。`features/core_manager/process.rs` 不依赖 `app` 或 GPUI。

## 2. 状态机

```rust
pub enum CoreRunState {
    Stopped,                       // 没有已知进程
    Starting,                      // 已发起启动，等待进程存活或失败
    Running { pid: u32 },          // 进程存活且身份校验通过
    Stopping,                      // 已发送停止，等待退出
    Exited { code: Option<i32>, output: String }, // 进程意外退出，保留最后输出
    Failed(String),                // 启动前校验失败（文件缺失、-t 失败等）
}
```

转换规则：

- `Stopped → Starting`：用户点击启动，或自动启动。前置条件：内核二进制存在、`runtime.yaml` 已生成。
- `Starting → Running`：进程存活超过短暂等待（例如 1 秒）且身份校验通过。
- `Starting → Failed`：`-t` 校验失败或进程在等待期内退出。`Failed` 携带 `-t`/进程输出。
- `Running → Stopping → Stopped`：用户点击停止，发送终止信号并等待。
- `Running → Exited`：进程自行退出（非用户操作），保留日志尾部输出。退出码固定为未知（`code: None`），因为进程不是当前应用的子进程，应用重启后也无法再取得它的退出码。
- `Running`/`Exited`/`Failed` → `Starting`：重启时先 `Stopping` 再 `Starting`。
- 所有启停请求在 `Starting`/`Stopping` 期间被拒绝（按钮禁用），保证串行。

## 3. 启动前校验

启动前必须按顺序执行，任一失败进入 `Failed`：

1. 内核二进制存在（`mihomo_path()`）。
2. 调用 `runtime_config::regenerate`，确保 `runtime.yaml` 为最新。
3. 执行 `mihomo -d <data_dir> -f runtime.yaml -t`，捕获 stdout/stderr。失败则进入 `Failed`，携带输出的最后若干行。
4. geodata 就绪检查（阶段二完成前：若 geodata 缺失则直接进入 `Failed` 并说明原因，而不是让内核失败）。

`-t` 调用是同步的短任务，放在后台线程执行，结果通过通道回到 `App`。

## 4. 进程管理与 PID 记录

- 启动命令：`mihomo -d <data_dir> -f <data_dir>/runtime.yaml`，stdout/stderr 重定向到 `<data_dir>/core/mihomo.log`（追加写，便于排查）。
- PID 文件：`<data_dir>/core/mihomo.pid`，内容为 PID 与可执行路径（两行）。
- 内核作为独立进程运行（不随应用退出结束）：应用退出时不调用停止，不删除 PID 文件。
- 下次启动应用时，读取 PID 文件并校验（见第 5 节）。

### 停止

- 发送 `SIGTERM`，最多等待 5 秒；超时后发送 `SIGKILL`。
- 不引入 `libc` 直接依赖：`SIGTERM` 通过系统 `kill -TERM <pid>` 发送，`SIGKILL` 与子进程句柄的强制结束使用标准库 `Child::kill`（已有 PID 时使用 `kill -KILL <pid>`）。这样不新增 crate，符合技术变更流程的最小原则。
- 成功停止后删除 PID 文件。

### 为什么不直接用 libc

`libc` 已经作为间接依赖存在于 lockfile，但项目没有直接声明。直接调用 `libc::kill` 需要把它提升为直接依赖，这属于技术栈变更，需要单独的 ADR。当前用 `kill` 命令即可满足需求，因此暂不引入。

## 5. 身份校验（防误杀）

### 已验证的获取方式（macOS，2026-10-31）

- `ps -o comm= -p <pid>` 对 mihomo 返回**完整可执行路径**，路径中含空格时也完整保留（例如 `/Users/.../Application Support/clashbar/core/mihomo`）。
- 对普通命令（如 `sleep`），`comm` 只返回名字，不是完整路径。
- `ps -o command=` 不可用：路径含空格时无法可靠拆分第一个参数。
- `lsof -p <pid>` 对其他应用的进程无输出，不可依赖。

因此身份校验以 `ps -o comm=` 返回的完整路径为准，与 `mihomo_path()` 精确比较。对普通命令返回名字的情况会判为不匹配，这是安全的失败方向：宁可不接管，也不误杀其他进程。

判断一个 PID 是否是 **我们的** 内核，必须同时满足：

1. 进程存在（`kill(pid, 0)` 或 `ps -p`）。
2. 可执行完整路径等于 `mihomo_path()` 的规范化路径（`ps -o comm= -p <pid>`，比较完整路径，不比较进程名）。
3. PID 文件中记录的路径与当前 `mihomo_path()` 一致。

任一不满足则视为未运行，并删除过期的 PID 文件。**不接管** 路径不匹配的进程（例如 ClashBar 的 mihomo），即使名字相同。

## 6. 自动启动

- 配置项：`application.auto-core-start`（默认 `false`），写入 `src/config/default.yaml` 的 `application` 段，并在 `application_config` 提供 getter/setter。
- 应用启动时（`App::default` 之后、窗口创建后），若开关为真且内核已安装，则按第 2 节进入 `Starting`。
- 自动启动失败只更新状态，不弹出阻塞对话框。

## 7. 版本自动检查

- 进入内核管理页（`page.core`）时，触发一次本地版本读取（异步，不阻塞渲染）。
- 安装成功、启停后也刷新。
- 结果写入 `settings.current_version`；读取失败显示错误而不是旧值。
- 远程最新版本检查（`check_core_update`）保持不变。

## 8. 查看运行时配置

- 页面按钮打开只读对话框，内容为 `runtime.yaml` 全文（只读，使用等宽文本）。
- 文件不存在时显示"尚未生成运行时配置"，并提供生成按钮（调用 `regenerate`）。
- 读取失败显示错误。不提供编辑。

## 9. 页面与 UI

`page.core` 增加一个"运行状态"字段，展示 `CoreRunState` 对应文字：

| 状态 | 显示 | 可用按钮 |
|---|---|---|
| Stopped | 已停止 | 启动、查看运行时配置 |
| Starting | 启动中… | 无（禁用） |
| Running | 运行中（PID） | 停止、重启、查看运行时配置 |
| Stopping | 停止中… | 无（禁用） |
| Exited | 已退出（退出码未知，详见内核日志） | 启动、查看运行时配置 |
| Failed | 启动失败，显示原因 | 启动、查看运行时配置 |

- 自动启动开关放在同一页的"设置"分组，默认关闭。
- 所有错误文本可选中复制，不被截断到不可读。

## 10. 错误处理

- 每个失败路径都进入显式状态（`Failed`/`Exited`），携带原因，不静默。
- 进程输出只保留最后 N 行（例如 40 行）用于展示，完整输出在 `mihomo.log`。
- PID 文件损坏或无法读取：记录到状态的错误信息，视为未运行。

## 11. 测试策略

- `process.rs` 纯逻辑：
  - PID 文件的读写与解析（格式错误、缺失字段）。
  - 身份校验的路径比较（完全相同、同名不同路径、路径规范化）。
  - 状态转换（用纯函数表示转换表，逐条测试非法转换被拒绝）。
- 进程启停：用一个真实的、可控的子进程（如 `sleep`）验证 spawn、SIGTERM、SIGKILL 超时逻辑，不依赖真实 mihomo。
- 与真实 mihomo 的集成：`-t` 的结果依赖 geodata，阶段一只做"失败能被正确捕获并显示"的测试，阶段二完成后再做真实启动验证。
- 页面：状态到按钮可用性的映射用纯函数测试。

## 实现说明（与设计的差异）

- `probe_recorded(executable, pid_path, log_path)` 同时承担两件事：报告运行状态，并清理失效或陌生的 PID 记录。PID 记录存在但进程已消失时返回 `Exited`，PID 记录不存在或属于其他可执行文件时返回 `Stopped`。
- 运行中的内核由 `App::start_core_watch` 每 2 秒探测一次（在后台线程），状态离开 `Running` 时停止探测。
- 查看运行时配置弹窗的关闭按钮必须同时清除 `runtime_config_open`，否则页面渲染会重新打开弹窗（已在运行应用中发现并修复）。

## 12. 与现有模块的兼容性

- 不改变 `runtime.yaml` 的生成逻辑与格式。
- 不改变 `settings.yaml`、订阅数据。
- `application.yaml` 新增一个开关，旧文件缺少该字段时使用默认值 `false`（由 `deep_merge` 保证）。
- 内核日志写入 `core/mihomo.log`，不写入 `runtime.yaml`。
