# 0039：Windows 上用计划任务给内核提权

## 背景

TUN 需要管理员权限。macOS 上程序装一个 launchd 守护进程（`--core-service`），由它以 root 起内核；
Windows 上 `core_service` 没有任何实现，TUN 一开内核就起不来。

## 候选方案

1. **计划任务（最高权限）**：`schtasks /Create /XML`，`RunLevel=HighestAvailable`、`InteractiveToken`；
   建任务时弹一次 UAC，之后 `schtasks /Run` 不弹窗。
2. **每次启动弹 UAC**：`ShellExecuteEx(runas)` 拉起助手。最简单，但自动启动、订阅更新后重启内核都会弹。
3. **Windows 服务（SCM）**：装一次，之后不弹窗、不用登录也能跑；要把服务控制（
   `StartServiceCtrlDispatcher` 等）写出来，工作量大。

## 决策

方案 1。助手进程、命令协议和 macOS 一样，只是监听换成命名管道，注册换成计划任务。

细节上有三条：

- 任务属于**用户自己的账户**（`<UserId>` + `InteractiveToken`），不是 Administrators 组：
  不然普通权限的程序 `schtasks /Run` 启动它时又要提权。
- 任务**只注册一次**：任务在、且记下的程序路径没变时，`install` 只做 `schtasks /Run`，不弹 UAC。
- 命名管道**只建一次**、循环接客户端：每答一条就关掉重开的话，中间有一瞬间管道不存在，
  这时来的命令会被拒绝。

## 理由

- 用户体验和 macOS 一致：装的时候要一次管理员权限，之后不再打扰。
- 不用写服务控制代码；`schtasks` 是系统自带的，Win10/11 都有。
- 助手以用户自己的身份、提权运行，能访问用户的数据目录。

## 后果

- 助手只在用户登录时运行；注销后内核会被结束。
- 普通权限的程序结束不了提权的内核，停止必须走助手。
- 多了一个 `windows` crate 的特性集合（命名管道、`ShellExecuteEx`、COM）。
- 助手一次只接一个客户端：一个连上却一直不说话的客户端会把它卡住，只能卸载再装
  （程序自己的客户端都是连上立刻写命令）。
- 换程序位置（移动或重装）后要再弹一次 UAC 重新注册任务。

## 回退

把 `core_service` 的 Windows 分支去掉，Windows 上 TUN 仍然起不来（和现在一样）；
macOS 不受影响。
