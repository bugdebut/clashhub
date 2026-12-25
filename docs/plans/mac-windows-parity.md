# 更新 dev 并让 macOS 与 Windows 的 0.5.0 变更对齐：规划

## 目标

- 本地 `dev` 快进到 `origin/dev` 最新提交 `96d350e`（10 个 Windows 侧提交：面板双 tab、面板控制区、面板外部点击、订阅格式、gpui-kit 1.1.0 等）。
- 让 macOS 平台代码与 Windows 的最新行为对齐：通过 macOS 门禁、补齐 macOS 原生浮窗的浅色边框、右键浮窗打开面板时使用真实窗口坐标。

非目标：不改变 Windows 行为；不重做 macOS 失焦收起面板的策略；不发布、不推送。

## 验收标准

1. `git status` 显示 `dev...origin/dev` 同步，HEAD 为 `96d350e`。
2. `bash scripts/check.sh` 四项退出码均为 0（macOS，`stable-aarch64-apple-darwin` / rustc 1.100.1）。
3. macOS 浅色浮窗绘制与 Windows 相同的 1px `#D2D2D2`（alpha 0.9）边框，深色无边框；删除 macOS 死代码 `Colour::with_alpha`。
4. macOS 右键浮窗时面板锚点来自 `NSPanel.frame()` 的当前真实位置（`top_left_frame` 坐标转换），与 Windows 的 `window.bounds()` 一致，不再读取会被夹回主显示器的 `place(cx)`。
5. 新增单测：`top_left_frame` 坐标转换、`Look` 边框映射。
6. 文档：本计划、`docs/designs/mac-windows-parity.md`、`CHANGELOG.md` Unreleased、`docs/ui-map.md` 的 `shell.panel` 说明。

## 影响范围

- 区域 ID：`shell.panel`（面板锚点与浅色浮窗视觉）；状态浮窗没有独立区域 ID。
- 代码：`src/floating_window/mod.rs`、`src/floating_window/mac.rs`、`src/panel.rs`、`Cargo.toml`（为 `objc2-quartz-core` 显式声明边框方法所需特性）。
- 文档：`docs/plans/mac-windows-parity.md`、`docs/designs/mac-windows-parity.md`、`CHANGELOG.md`、`docs/ui-map.md`。

## 风险与假设

- CALayer 的 1px 边框画在圆角卡片内沿，与 GPUI `border_1()` 的位置一致，圆角由 `masksToBounds` 保持。
- `top_left_frame` 以主显示器高度换算 Y，与 `mouseUp` 原有换算及 `place_in` 的坐标口径一致；跨显示器负坐标由单测覆盖。
- 未在 macOS 桌面真机目视复验边框与多显示器右键定位（仅编译与单测）；Windows 未重新运行。
- `origin` 的 SSH 拉取因 publickey 失败，改用 HTTPS 拉取同一远端 `dev`；未推送。

## 验证命令

- `git status --short --branch`
- `bash scripts/check.sh`

结果见「实施记录」。

## 实施记录

- `dev`：`git checkout dev && git merge --ff-only origin/dev` 从 `0762ab2` 快进到 `96d350e`（`origin` 的 SSH 因 publickey 被拒，改用 HTTPS fetch 同一远端）。`main` 仍为 `b643fa2`，未改；未推送。
- 代码：`src/floating_window/mod.rs`（移除 `Colour::with_alpha`；`Look` 加 `border`；`look_of`；`bounds()` 读真实窗口帧；新增边框映射单测）、`src/floating_window/mac.rs`（`bounds()` / `top_left_frame`、`set_border`、`mouseUp` 复用换算、坐标换算单测）、`src/panel.rs`（`toggle_from_floating` 调用无参 `bounds()`）、`Cargo.toml`（`objc2-quartz-core` 显式 `objc2-core-foundation` / `objc2-core-graphics`）。
- 门禁（`bash scripts/check.sh`，`stable-aarch64-apple-darwin` / rustc 1.100.1）：
  - 修复前：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0（1 条 `with_alpha` dead_code 警告）、`cargo test` 退出码 0（959 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 101。
  - 修复后：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（**961 通过 / 0 失败 / 2 忽略**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0，脚本输出「四道检查都过了」。
- 未验证：Windows 门禁未运行；macOS 桌面真机未目视复验浅色边框与多显示器右键定位。
