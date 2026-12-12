# 隔离验证工具

这三个脚本用来**看一眼真的跑起来是什么样**，又不碰开发者自己的数据：

- `prepare-appdata.ps1` —— 复制一份数据目录，关掉自动启动，把控制器指向假内核；
- `fake-core.ps1` —— 假内核：按订阅库里的真实数据回答程序的问题；
- `capture.ps1` —— 截图、点击、滚轮。

它们不参与构建、不进 CI，只在手工验证的时候用。

## 为什么需要它们

程序和内核之间走的是**本地套接字**（Windows 上是命名管道 `\\.\pipe\clashhub-mihomo`，
其他系统是数据目录里的 `mihomo.sock`）✓，那是程序自己的通道 ✓（ADR 0036 ✓、ADR 0044 ✓）✓。所以：

- 想看程序在**自己的数据**上跑成什么样 → 复制一份数据目录 ✓，把 `%APPDATA%` 指过去就行 ✓；
- 想看程序在**没有内核**时跑成什么样 → 让它去问一个假内核 ✓。

假内核只能过 TCP ✓，程序却只走本地套接字 ✓ → `prepare-appdata.ps1` 把副本的 `runtime.yaml`
里的本地套接字**删掉** ✓，换成 `external-controller: 127.0.0.1:19090` ✓，程序就改走 HTTP 去问假内核 ✓。

**注意**：程序改了 mihomo 设置之后会重写 `runtime.yaml` ✓，本地套接字会被写回去 ✓ →
再跑一次 `prepare-appdata.ps1` 就行 ✓。

## 用法

### 1. 准备隔离副本

```powershell
pwsh -NoProfile -File scripts\verify\prepare-appdata.ps1
```

它会打印副本的位置（默认 `target\verify-appdata-<时刻>\` ✓）和起程序的命令 ✓。
副本已经在了的时候，它只再改一遍设置 ✓。

### 2. 起假内核

```powershell
pwsh -NoProfile -File scripts\verify\fake-core.ps1 -Port 19090
```

它从 `%APPDATA%\clashhub\subscriptions.sqlite3` 读分组 ✓、出口分组 ✓ 和节点 ✓，
造出 `/proxies` 的回答 ✓。找不到 sqlite3 时它会说清楚怎么装 ✓；
没有数据库时它给一份空的载荷 ✓。

### 3. 起程序

```powershell
$env:APPDATA = "<上面打印的副本位置>"
Start-Process target\debug\ClashHub.exe
```

**先关掉正在跑的 ClashHub** ✓：两个实例会抢同一个数据目录 ✓ 和同一个命名管道 ✓。

### 4. 截图 / 点击 / 滚轮

```powershell
# 机器上都有哪些窗口
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action list

# 给进程号拍一张
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action shot -TargetPid 1234 -Out target\shots\v.png

# 放到最大 / 改大小
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action maximize -TargetPid 1234
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action resize -TargetPid 1234 -Width 1600 -Height 900

# 点一下（坐标是**图片**上的坐标）
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action click -TargetPid 1234 -X 100 -Y 200

# 滚一下（负数往下）
pwsh -NoProfile -File scripts\verify\capture.ps1 -Action wheel -TargetPid 1234 -X 100 -Y 200 -Delta -300
```

图片默认是窗口的一半大小 ✓（屏幕缩放 200% 时程序按两倍像素画 ✓），
所以图上的坐标是屏幕坐标的一半 ✓ → 脚本自己乘回去 ✓。

## 收工

```powershell
Stop-Process -Id <pid> -Force
```

副本在 `target\` 下 ✓，清理仓库时一起没了 ✓；要留着就自己留着 ✓。

## 注意

- 这些脚本只在本机跑 ✓，**不会**进 CI ✓：它们要看真的窗口 ✓。
- 假内核给的是**静态**数据 ✓：延迟是 `-Latency` 定的 ✓，连接和日志都是空的 ✓。
- 改 `runtime.yaml` 用的是文本替换 ✓：键的写法跟程序写出来的一样（`键: 值`）就行 ✓。
- 副本里的自动启动都关掉了 ✓（开机启动 ✓、静默启动 ✓、订阅自动更新 ✓、内核自动启动 ✓、悬浮窗 ✓），
  但**系统代理**是跟着内核的状态走的 ✓ → 假内核会让程序以为内核在跑 ✓，
  所以真机验证时看一眼系统代理的状态 ✓。
