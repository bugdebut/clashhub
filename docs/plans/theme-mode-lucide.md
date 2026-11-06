# 规划：主题模式与 Lucide 图标

> 历史计划。直接 `gpui-kit-assets` 依赖已在后续组件迁移中移除，当前统一使用 `gpui_kit::assets` 重导出；见 `gpui-kit-mihomo-persistence.md`。

## 问题与目标

固定深色 RGB 与 GPUI Kit 默认主题混用，导致深色模式下侧栏按钮文字对比度不足。需要让 Shell 和页面使用语义主题色，并在 `shell.main_menu` 右上角提供浅色/深色切换。

## 验收标准

1. 侧栏选中与未选中项在两种模式下均使用 GPUI Kit 主题样式，不再以固定深色背景承载浅色主题文字。
2. 主菜单右侧图标按钮可切换 `ThemeMode::Light/Dark`；Moon 表示深色，Sun 表示浅色，并有操作提示。
3. Shell、状态栏和现有页面主要表面、边框、文字使用 `cx.theme()` 语义 token，切换后不遗留固定深色页面。
4. `gpui-kit-assets` 成为直接依赖，仅注册 Sun/Moon 两个额外 SVG，不嵌入完整 1,830 图标目录。
5. 不增加页面导航项目，不改变已有页面 ID。

## 技术选型与影响

- 采用 `gpui-kit-assets 0.8.1`：与 GPUI Kit 同版本，包含 Lucide 1.43.0 图标，类型和资源加载兼容。
- 替代方案 `lucide-gpui 1.0.0`：面向另一 GPUI 集成，可能产生重复/不兼容 GPUI 类型，不采用。
- 许可证：crate Apache-2.0；Lucide SVG ISC，部分 Feather 衍生图标 MIT，由依赖保留完整声明。
- 影响：Cargo.toml/lockfile、资源组合、Shell 与页面颜色；不影响业务数据、网络和发布配置。
- 风险：图标未注册会空白；升级 GPUI Kit 时必须同步升级 assets。仅选择两个图标以限制体积。

## 回退

移除直接 assets 依赖和 AppAssets 组合即可回到默认资源；恢复固定颜色仅是代码回退，不建议保留混用。

## 验证与检查清单

- [x] 问题、目标、非目标、验收、替代方案、许可证与回退已记录。
- [x] 直接依赖、lockfile、架构和技术栈文档更新：`gpui-kit-assets 0.8.1` 在 `Cargo.toml`，`docs/technology/stack.md` 已登记，`docs/architecture.md` 与 `docs/ui-map.md` 的主菜单职责已更新。
- [x] `cargo fmt --check`、`cargo check`、`cargo test`（9 通过）、`cargo clippy --all-targets --all-features -- -D warnings` 实际运行均通过（2026-10-28，macOS aarch64，stable toolchain）。
- [x] `cargo tree` 检查 assets/GPUI 版本一致：`gpui-kit 0.8.1` 与 `gpui-kit-assets 0.8.1` 同版本；许可证依据依赖元数据（crate Apache-2.0，Lucide SVG ISC）。
- [ ] 安全审计命令未运行（项目未配置 cargo-audit）；无网络/凭据攻击面变化。
- [x] 跨平台验证未运行（当前仅 macOS 构建环境）；已在 macOS 真机手动视觉验证：浅色/深色切换按钮（Lucide Sun/Moon）工作正常，两种模式下侧栏选中与未选中项对比度正常。
