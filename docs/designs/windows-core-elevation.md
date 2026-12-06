# 设计：Windows 上给内核提权

## 模块

- `src/features/core_service/service.rs`：助手进程。命令的处理（起、停、重启内核、写日志）是通用的；
  监听分平台：Unix 用 `UnixListener`，Windows 用命名管道（`CreateNamedPipeW` + `ConnectNamedPipe`）。
- `src/features/core_service/mod.rs`：程序这一侧。`is_running` / `send` 在 Windows 上走命名管道；
  `is_installed` / `install` / `uninstall` 走计划任务。
- `src/main.rs`：`--core-service <数据目录>` 在 Windows 上也进助手。
- `src/app.rs`、内核管理页：流程不变（检测 TUN → 装服务 → 发 `start`）。

## 命名管道

- 名字：`\\.\pipe\clashhub-core-service`。
- 服务端：`PIPE_ACCESS_DUPLEX`、字节模式、等待模式、`PIPE_REJECT_REMOTE_CLIENTS`、一个实例；
  **管道只建一次**，之后循环「等连接 → 读一行命令 → 做它 → 写一行回答 → `FlushFileBuffers`
  → 断开 → 回到等待」。管道如果每答一条就关掉重开，中间会有一瞬间不存在，这时来的客户端会被
  拒绝（`ERROR_FILE_NOT_FOUND`）。客户端在 `ConnectNamedPipe` 之前就走掉时（`ERROR_NO_DATA`）
  断开后继续等下一个。
- 客户端：`is_running` 用 `WaitNamedPipeW(name, 0)`——有空闲实例立刻为真，全忙时是
  `ERROR_SEM_TIMEOUT`（也算在运行），管道不存在才是没在运行；`send` 在两秒内反复问
  `WaitNamedPipeW(name, 0)`（没有实例和全忙都继续等），再打开、写命令、读回答；读回答在单独的
  线程里做，上限 30 秒，助手一直不回答时调用方拿到「内核服务没有回答」而不是一直挂着。
- 助手里的错误写进内核日志（`init_core_writer` + `core_line`），因为助手没有控制台。

## 计划任务

- 任务名：`ClashHubCoreService`（不带空格：它要进 `cmd` 跑的命令行，不用加引号）。
- 用 XML 注册（`schtasks /Create /XML <文件> /TN <名字> /F`）：`<RunLevel>HighestAvailable</RunLevel>`、
  `<LogonType>InteractiveToken</LogonType>`、`<UserId>`（`USERDOMAIN\USERNAME`，任务属于用户自己的
  账户而不是 Administrators 组，否则启动它又要提权）、**没有 `<Triggers>`**（任务只按需运行）、
  `<AllowStartOnDemand>true</AllowStartOnDemand>`、`<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>`；
  动作是程序自己，参数 `--core-service "<数据目录>"`。XML 用 UTF-16（带 BOM）写。
- 建任务和删任务要管理员权限：`ShellExecuteExW`（`runas`、`SEE_MASK_NOCLOSEPROCESS`、`SW_HIDE`），
  等进程结束并看退出码；用户取消 UAC 时给出「没有授予管理员权限」。
- **只注册一次**：任务已存在、且 `core-service-task.txt` 里记的程序路径和现在一样时，`install`
  只做 `schtasks /Run`（普通权限、不弹 UAC）；任务不存在或程序换了位置才再提权注册。
- 启动任务：`schtasks /Run /TN <名字>`（普通权限即可）；
  查询是否安装：`schtasks /Query /TN <名字>` 的退出码。
- 卸载：一次提权里做完 `cmd /c schtasks /End /TN <名字> & schtasks /Delete /TN <名字> /F`
  （`/End` 也要管理员权限，分两次做会弹两次 UAC）。

## 状态与数据流

和 macOS 相同：程序（TUN 打开）→ 服务在不在 → 不在就安装并拉起 → 等管道出现 → 发 `start` →
  助手起内核、写 PID 文件 → 程序读 PID 文件确认。停止时程序发 `stop`（普通权限结束不了提权的内核）。

## 错误与空状态

- UAC 被取消：安装返回「没有授予管理员权限」，页面照旧显示原因。
- 任务没起来（管道一直不出现）：程序等 10 秒后仍发 `start`，由助手报「连不上」。
- 助手被一个连上却一直不说话的客户端卡住：助手一次只接一个客户端，这时只能「卸载服务」再装
  （程序自己的客户端都是连上立刻写命令，正常不会发生）。
- 助手里的命令失败：回答 `错`，原因写进内核日志。
- 助手是提权进程，它建的管道用的是默认安全描述符：同一个用户的普通权限进程一般能连上；万一连不上
  （表现为「连不上内核服务」），要给 `CreateNamedPipeW` 传一份只放行当前用户的 `SECURITY_ATTRIBUTES`。
  这一点只能装一次服务才能看出来。

## 测试策略

- 单测（Windows）：任务 XML 的内容（最高权限、交互式登录、属于用户自己的账户、没有触发器、
  任务名不带空格）；命名管道的一问一答（测试里起一个只回答固定内容的助手，用 `is_running_at` /
  `send_over` 连问三次，确认第二、三次也能连上——管道在两次回答之间一直在）。
- 本机探测（不需要提权）：用同样形状、`<RunLevel>LeastPrivilege</RunLevel>` 的 XML
  `schtasks /Create /XML` 建临时任务 → `/Query` → `/Delete /F`，确认 XML 形状被接受、
  `/Query` 的退出码能区分「装了」和「没装」。
- 手动（要用户点）：装服务（弹一次 UAC）→ 开 TUN 启动内核 → 停止 → 卸载；确认第二次启动不再弹 UAC。
