# macOS 的开机自启动

## 目标

「开机自启动」开关在 macOS 上也能用：用户登录时程序自己启动。Windows 上已经有了（写注册表的登录项），这次不动它。

## 做法

写当前用户的 launch agent：`~/Library/LaunchAgents/com.clashhub.app.plist`。

- `RunAtLoad`：登录时启动。
- `LimitLoadToSessionType = Aqua`：只在有窗口服务器的会话里启动。
- `ProgramArguments` 是程序自己的路径（`current_exe()`），所以程序被挪动后，程序启动时 `apply(true)` 会把它改到新位置。
- 不需要管理员权限。
- **只写文件，不 `launchctl bootstrap`**：launchd 在下次登录时自己读它，现在多起一个实例没有意义。
- 关掉时删掉文件；正在跑的实例不受影响。

## 验收标准

1. 开关在 macOS 上可点，说明文字说的是 macOS 的做法。
2. 打开后文件出现在 `~/Library/LaunchAgents`，`plutil -lint` 通过。
3. 程序被挪动后启动，登录项跟着改到新位置。
4. Windows 的逻辑与测试不动；其他系统仍然灰掉。
5. 门禁：fmt、check、test、clippy 全过。

## 风险

- launchd 只在下次登录时读这个文件，所以打开开关不会立刻多起一个实例。
- 卸载程序不会自动删这个文件（和 Windows 的登录项一样）。
