# Windows 上给内核提权：计划任务（最高权限）

## 规划

**目标**

在 Windows 10/11 上，TUN 打开时内核也能启动：程序以「内核服务」的名义让一个提权的助手进程去起内核，
和 macOS 的 launchd 守护进程是同一个模型。

**现状**

`core_service` 只有 macOS 的实现：launchd 守护进程 + Unix 套接字。其它系统上 `install`、
`uninstall`、`send` 直接返回「这个系统还没有让内核提权的办法」，`is_running` 恒为 `false`。
TUN 需要管理员权限，所以 Windows 上开了 TUN 内核就起不来。

**做法**

- 助手进程还是程序自己（`--core-service <数据目录>`），Windows 上把监听从 Unix 套接字换成命名管道
  `\\.\pipe\clashhub-core-service`；命令和回答与 macOS 一样（`start` / `stop` / `restart`，回答 `好` / `错`）。
- 「安装服务」用计划任务注册表项（XML）建一个最高权限、只在登录时运行的任务，命令是程序自己带
  `--core-service`；建任务要管理员权限，所以用 `ShellExecuteEx` 的 `runas` 弹一次 UAC。
- 之后启动内核不再弹窗：程序用 `schtasks /Run` 拉起任务，等管道出现，再发 `start`。
- 「卸载服务」先结束任务（`schtasks /End`），再删任务（同样弹一次 UAC）。

**不做的事**

- 不做 Windows 服务（SCM）：要写服务控制代码，工作量大得多。
- 不每次启动都弹 UAC。
- 不改 macOS 的实现。

**验收标准**

1. 命名管道的一问一答在测试里跑通（起一个假的助手，`is_running` 为真、`send` 拿到 `好` / `错`）。
2. 任务 XML 的内容正确（最高权限、交互式登录、命令与参数）。
3. 用一份不需要提权的 XML 在本机验证 `schtasks /Create /XML` 能建、能查、能删。
4. 四道门禁通过。
5. 手动：装服务（弹一次 UAC）→ 开 TUN 启动内核 → 停止 → 卸载。

**风险**

- 提权的那一步（UAC）和真正起内核没法在自动化测试里做，只能手动验证。
- 助手是提权进程，程序（普通权限）连它的命名管道：管道的默认安全描述符给了创建它的用户，
  同一个用户的普通权限进程能连上；别的用户连不上（另加 `PIPE_REJECT_REMOTE_CLIENTS`）。
- 普通权限的程序不能结束提权的内核（完整性级别），所以停止内核必须走助手——和 macOS 一样。
- 计划任务只在用户登录时运行（`InteractiveToken`）：注销后助手和内核会被结束。

## 结果

1. 命名管道一问一答：测试里连问三次都通（`the_service_answers_over_the_pipe`）。中途发现并修掉一个
   真问题：助手每答一条就关管道重开，中间一瞬间管道不存在，第二次连接报「系统找不到指定的文件」。
   现在管道只建一次、循环接客户端，客户端在两秒内重试。
2. 任务 XML：单测断言最高权限、交互式登录、属于用户自己的账户、没有触发器、任务名不带空格。
3. 本机探测：用同样形状、`LeastPrivilege` 的 XML 建临时任务 → 查 → 删，全部成功；不带 `<Triggers>`
   的 XML 被 `schtasks` 接受，`/Query` 的退出码能区分装了和没装。
4. 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets
   --all-features -- -D warnings`（结果见提交时的说明）。
5. 手动部分（装服务弹 UAC、开 TUN 起内核、停止、卸载、第二次启动不再弹 UAC）：**还没做**，
   要用户点一次「安装服务」才能验证。
