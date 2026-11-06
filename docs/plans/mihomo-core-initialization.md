# 规划：mihomo 核心初始化下载

## 目标

应用在启动时检查 `core/` 目录。若目录中不存在 `mihomo` 可执行文件，则自动从 GitHub 最新 Release 下载适合当前操作系统、CPU 架构及指令集等级的 mihomo 二进制，并在工作区显示初始化页面，实时展示下载进度与下载版本。

## 验收标准

1. 启动时自动创建 `core/` 目录（若不存在）。
2. 检测 `core/mihomo`（Windows 为 `core/mihomo.exe`）是否存在。
3. 若不存在，工作区显示 `page.initialization` 初始化页面。
4. 调用 `https://api.github.com/repos/MetaCubeX/mihomo/releases/latest` 获取最新版本信息。
5. 根据当前 OS、架构和 x86_64 指令集等级选择正确的 Release Asset：
   - macOS / Linux：`.gz`
   - Windows：`.zip`
   - `amd64` 时在 `compatible`（v1）、`v2`、`v3` 中按 CPU 特性选择最高兼容等级。
6. 下载过程中每 100 ms 刷新一次进度（已下载字节 / 总字节 / 百分比 / 当前版本号）。
7. 解压并写入 `core/mihomo`，Unix 系统设置可执行权限。
8. 下载成功后显示版本号并自动跳转至 `page.dashboard`。
9. 失败时在初始化页面显示错误信息并提供“重试”按钮。
10. 不影响已存在 `core/mihomo` 时的正常启动流程。

## 受影响区域与模块

- **页面 ID**：新增 `page.initialization`
  - 源文件：`src/pages/initialization.rs`
- **页面调度**：`src/pages/mod.rs`（注册新页面）
- **应用状态**：`src/app.rs`（初始化检测、下载任务调度、状态持有）
- **业务逻辑**：新增 `src/features/core_manager/`
  - `mod.rs`：公共接口与状态类型
  - `platform.rs`：平台检测与 Asset 名称选择
  - `download.rs`：GitHub API 查询、下载、解压、安装
- **技术栈**：新增网络/压缩依赖，需更新 `docs/technology/stack.md`
- **UI 地图**：`docs/ui-map.md`、`ui-regions.json`

## 测试策略

- 单元测试：`src/features/core_manager/platform.rs` 中平台映射与 Asset 名称生成。
- 单元测试：GitHub Release JSON 解析（使用本地 JSON 字符串 mock）。
- 集成测试：下载流程默认 `#[ignore]`，避免 CI 网络依赖；本地可手动运行。
- 门禁：`cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings`。

## 风险

- GitHub API 速率限制或未响应导致初始化失败。
- 新增 `reqwest`、`flate2`、`zip` 等依赖会显著增加编译体积与时间。
- GPUI Kit 与同步下载线程之间的状态同步需要小心处理，避免跨线程直接操作 Entity。
- Windows 下 `.zip` 解压、Unix 下可执行权限设置需要平台条件编译。
- CPU 指令集检测在交叉编译或模拟器环境下可能不准确，保守降级策略可降低风险。
