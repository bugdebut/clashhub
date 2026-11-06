# 设计：设置页与内核版本管理

## 组件与状态边界

- `features/core_manager` 拥有 Release/Asset 数据模型、GitHub API、平台资产匹配、下载安装和 `mihomo -v` 版本读取，不依赖 UI。
- `App` 拥有 `SettingsState` 及后台任务句柄，负责异步结果回写与通知。
- `pages/settings` 只渲染设置区、版本列表及交互事件；展开项、modal、加载/错误/下载状态由 `SettingsState` 持有。
- `pages/mod.rs` 将 `App` 与 `Context<App>` 传入设置页，Shell/Workspace 职责不变。

## 数据流

1. 启动时同步执行一次 `mihomo -v` 获取展示版本，失败信息进入内核区。
2. 打开版本 modal 时启动 Release 加载：工作线程顺序请求 `?per_page=100&page=N`，末页不足 100 条结束；过滤 draft，保留 prerelease。
3. 加载期间显示进度状态，失败显示错误和重试，成功显示可滚动列表。
4. 点击展开仅更新 `expanded_release`；说明以纯文本显示。
5. 点击下载时克隆所选 Release，工作线程按当前平台选择资产并复用下载/解压逻辑；`Arc<RwLock<DownloadProgress>>` 回报字节数、总量和速度。
6. 安装成功后更新当前版本和成功状态；失败显示版本及错误，不离开设置页。

## 状态与空/错误状态

- Release：`Idle / Loading / Loaded / Failed`。
- 内核更新：`Idle / Downloading / Failed / Succeeded`。
- 无 Release、无说明、未安装、版本读取失败均有明确文本。
- 下载期间禁止启动第二个内核更新任务，避免同时写同一目标。

## 下载速度

下载器按至少 500ms 的字节增量与耗时计算 `bytes_per_second`，UI 每 100ms 读取共享状态。初始化页左侧保留“已下载/总量（百分比）”，右侧改为速度；版本更新状态复用相同格式。

## 测试策略

- Release 数组解析，包括说明、prerelease、draft 和 assets。
- 版本输出解析、下载速度默认值及资产匹配沿用/补充单元测试。
- 执行 `cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings`。
- 不进行真实 Release 下载覆盖测试，以免测试替换开发机内核；网络与手动 UI 验证单独报告。
