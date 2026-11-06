# 0004：使用平台应用数据目录

## 决定

mihomo 内核、临时下载文件和后续配置统一从 `app_data_dir()` 派生，不使用进程当前工作目录。

- macOS：`~/Library/Application Support/yanet-clash`
- Linux：`$XDG_DATA_HOME/yanet-clash` 或 `~/.local/share/yanet-clash`
- Windows：`%APPDATA%/yanet-clash`

## 原因

`cargo run`、Finder 启动和安装后的应用可能具有不同工作目录。相对路径会分散内核与配置，并使发布版本在只读或不可预期位置写入文件。

## 兼容与验证

不自动迁移或删除仓库原有 `core/`。新位置缺少内核时沿用初始化下载流程。路径环境变量缺失时返回错误，不回退到仓库目录。通过项目编译、测试和 Clippy 验证调用点。
