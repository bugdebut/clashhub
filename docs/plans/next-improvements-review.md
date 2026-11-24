# 后续完善项评审计划

## 目标

对当前实现做一次只读评审，找出已经完成的功能之外仍需完善的真实问题，并按影响和投入给出后续顺序；本次不直接修改产品实现。

## 验收标准

- 覆盖功能完整性、可靠性、测试与发布工程、文档一致性。
- 每项结论尽量给出可定位的源码或文档证据。
- 区分已确认的问题、尚未验证的风险和可选的产品增强。
- 运行当前平台可执行的质量检查，并如实记录结果。
- 不把 README 中已明确标注为未实现的功能误报为已实现。

## 影响范围

- 页面：`page.dashboard`、`page.subscriptions`、`page.nodes`、`page.policy_groups`、`page.connections`、`page.logs`、`page.tests`、`page.settings`、`page.core`、`page.mihomo`、`page.about`、`page.initialization`，以及未列出的遗留页面 `page.projects`、`page.tasks`。
- 外壳：`shell.root`、`shell.main_menu`、`shell.sidebar`、`shell.workspace`、`shell.status_bar`。
- 模块：`src/app.rs`、`src/features/`、`src/pages/`、`scripts/`、测试与项目文档。

## 方法

1. 核对 README、架构和 UI 地图与当前模块、页面注册和功能状态。
2. 分领域检查产品/UI 完整性、核心业务可靠性、测试/构建/发布工程。
3. 检查显式 TODO、占位实现、未实现配置和遗留代码。
4. 执行格式、编译、测试和 Clippy 检查；仅把实际执行结果作为结论。
5. 输出按优先级排序的完善清单，不在本次评审中实施修复。

## 风险

- 当前环境为 macOS，Windows/Linux 专属路径无法由本机测试完全覆盖。
- 自动检查不能替代真实订阅、内核、系统代理、托盘和管理员服务的手动测试。
- 大范围评审只能抽样验证运行行为，结论需区分静态证据和实测结果。

## 检查记录

- `rustup show active-toolchain`：`stable-aarch64-apple-darwin`，由根目录 `rust-toolchain.toml` 覆盖选择，未变更工具链。
- `cargo fmt --check`：退出码 0。
- `cargo check`：退出码 0。
- `cargo test`：退出码 0；564 通过、0 失败、1 忽略。
- `cargo clippy --all-targets --all-features -- -D warnings`：退出码 0。
- 未进行真实内核、订阅、系统代理、托盘、管理员服务及 Windows/Linux 手动测试。
