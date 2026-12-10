# macOS 开机自启动：设计

## 组件边界

| 模块 | 负责 |
|---|---|
| `src/features/auto_launch/mod.rs` | 平台分发；`macos` 子模块写/读/删登录项。 |
| `src/pages/settings/application_settings.rs` | 开关在 Windows 与 macOS 上可点，说明文字按平台给。 |

`is_enabled` / `set_enabled` 保持原来的签名，`main.rs` 的 `apply` 不用改。

## 状态归属

登录项就是磁盘上的一个文件：`~/Library/LaunchAgents/com.clashhub.app.plist`。没有内存状态。

## 数据流

```
开关 / 程序启动时的 apply(enabled)
  → macos::set_enabled(true)   写 plist（原子写）
  → macos::set_enabled(false)  删 plist
  → macos::is_enabled()        文件在、且里面是程序现在的路径
```

## 错误与空状态

- 写不了（目录建不了、文件写不了）：把原因交回去，设置页写日志、开关不动。
- 文件在但指向别处：`is_enabled` 答 `false`，`apply(true)` 会重写。
- 关掉时文件不在：什么都不做。

## 测试策略

- `agent_path_in`：文件在 launchd 会找的地方。
- `plist`：有 `RunAtLoad`、`Aqua`、标签和程序路径；路径里的 `&` 被转义。
- 渲染测试：开关在 Windows 与 macOS 上不灰；点它的测试只在不能写的系统上跑（免得在测试机上写登录项）。
