# 规划：初始化下载速度与内核版本设置

## 目标

优化初始化下载信息，新增可用的设置页内核管理：展示当前版本、分页获取 mihomo 全部 Release、展开版本说明，并下载指定版本替换当前内核。

## 验收标准

1. `page.initialization` 下载时仅显示一个百分比，另一处显示实时下载速度。
2. `page.settings` 分为“内核、应用、系统代理、TUN、DNS”五个区域。
3. 内核区展示当前已安装版本；未安装或版本读取失败时显示明确状态。
4. 点击“版本选择”打开 modal；后台从 `https://api.github.com/repos/MetaCubeX/mihomo/releases` 以每页 100 条分页获取全部非草稿版本。
5. Release 列表可滚动，每个版本可展开/收起版本说明；空说明显示空状态。
6. 点击对应版本“下载”后选择本平台资产、显示下载进度/速度，成功后替换 `core/mihomo` 并刷新当前版本；失败时保留可见错误并允许重试。
7. 应用、系统代理、TUN、DNS 区本次仅展示分区说明和“暂无可配置项”空状态，不宣称已实现配置。
8. 保持现有启动初始化流程与页面 ID 不变。

## 受影响页面/区域 ID

- `page.initialization`：下载速度和百分比展示。
- `page.settings`：五个设置区、内核版本选择 modal。
- 不修改 Shell 导航与区域 ID。

## 受影响模块

- `src/pages/initialization.rs`
- `src/pages/settings.rs`（按复杂度拆为页面目录）
- `src/pages/mod.rs`
- `src/app.rs`：设置状态、Release 加载和版本更新任务。
- `src/features/core_manager/{mod.rs,download.rs}`：进度速度、Release 元数据、版本读取、指定版本安装。
- 测试：上述业务模块单元测试及项目质量门禁。

## 风险

- GitHub API 分页请求可能受速率限制；加载失败必须可见且可重试。
- 下载与安装为同步 I/O，必须在工作线程执行，避免阻塞 GPUI。
- 同名版本可能同时是 prerelease；UI 应标记，但不能过滤正式版以外版本。
- 当前内核运行时替换行为不在本任务范围内；本次仅替换磁盘二进制。
- Release 说明为纯文本展示，不实现 Markdown 渲染。
