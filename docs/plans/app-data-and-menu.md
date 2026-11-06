# 规划：主菜单与应用数据目录

## 目标

移除主菜单导航项目，设置页仅由左侧导航进入；将 mihomo 内核及后续应用数据从当前工作目录迁移到平台应用数据目录。

## 验收标准

1. `shell.main_menu` 不显示任何导航项目，保留现有顶栏外观与应用标题。
2. `shell.sidebar` 的“应用设置”入口保持可用，页面 ID 不变。
3. `cargo run` 和发布版本均不把 `core/` 创建到仓库或进程当前工作目录。
4. macOS 使用 `~/Library/Application Support/yanet-clash/core`；Linux 使用 `$XDG_DATA_HOME/yanet-clash/core`（未设置时为 `~/.local/share/yanet-clash/core`）；Windows 使用 `%APPDATA%/yanet-clash/core`。
5. 下载、临时文件、版本读取与安装检查统一使用新路径。
6. 无法确定平台数据目录时返回可见错误，不静默回退到仓库目录。

## 受影响 ID 与模块

- `shell.main_menu`：`src/ui/main_menu.rs`。
- `shell.root`：仅调整主菜单 render 调用。
- `shell.sidebar`：确认入口，无需代码变更。
- `src/features/core_manager/{mod.rs,download.rs}`：应用数据目录、内核路径和 IO 错误传播。
- 文档：架构、README、设计记录。

## 测试与风险

- 执行格式化、编译、单元测试和 Clippy。
- 验证路径推导，不自动迁移或删除仓库已有的 `core/`，避免未经确认删除用户文件。
- 首次使用新路径时若应用数据目录尚无内核，会执行一次下载；旧仓库内核不自动迁移。
