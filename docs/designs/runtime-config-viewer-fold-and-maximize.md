# 设计：运行时配置查看器——折叠占位与最大化

对应计划：`docs/plans/runtime-config-viewer.md`（"再次确认"一节）。
技术变更：vendored `gpui-base 0.8.1`，见 `docs/decisions/0010-vendored-gpui-base-fold-placeholder.md`（待补）。

## 1. 目标

1. 折叠的代码块在首行末尾显示占位文字，例如折叠 `tun` 时显示 `tun: [...]`。
2. 运行时配置编辑器区域可以最大化，填满程序窗口。
3. 不改变其它输入框、文本域的外观与行为。

## 2. 已确认的源码事实

| 项 | 位置 | 结论 |
|---|---|---|
| 折叠只隐藏行 | `gpui-base/src/input/editor/display_map/fold_map.rs` | 首行原样显示，没有尾部占位 |
| 行布局类型 | `gpui-base/src/input/editor/display_map/inline_line.rs` | `InputLine`、`InlineFragment` 为 `pub(crate)`，外部无法追加内容 |
| 逐行绘制 | `gpui-base/src/input/base/element.rs` 的 `paint` 与 `layout_fold_icons` | 可见行逐个绘制，折叠首行的末尾位置可以得到 |
| token 机制 | `install_token_presentation` | `#[doc(hidden)]`，"Not part of the supported API"，不采用 |
| 弹窗尺寸 | `gpui-component/src/dialog/dialog.rs:657-692` | 宽高由 `view_size - margin * 2` 限制，无"填满"选项 |
| 侧边面板 | `gpui-component/src/sheet.rs` | 有 `size(DefiniteLength)`，可设为 `relative(1.)`，但贴边显示 |

## 3. 折叠占位（gpui-base 补丁）

- 在 `element.rs` 中，对 `is_folded == true` 的首行，于行尾（文本末端之后）绘制占位文字。
- 占位文字的来源：编辑器状态上的可选字段（例如 `fold_placeholder: Option<Arc<dyn Fn(usize) -> SharedString>>`），由调用方设置。默认 `None`，行为与原版完全一致。
- 调用方（项目）提供的占位内容：`tun` 块返回 `tun: [...]`，即"首行文本的键名 + `: [...]`"；为简单起见，占位统一为 `[...]` 拼接在首行末尾。
- 占位文字的颜色使用 `muted_foreground`，与行号一致，不抢占注意力。

补丁范围（只允许这两处）：

1. `element.rs`：折叠首行绘制占位。
2. `state.rs` 或 `editor/mod.rs`：暴露 `fold_placeholder` 的 setter，标注为本项目使用。

不修改 gpui-component 的任何代码。

## 4. 编辑器最大化

两种方案，需要用户选择：

**方案 M1：Sheet 面板（不改 gpui-component）**
- 使用 `open_sheet_at(Placement::Bottom 或 Right, ...)`，`size(relative(1.))`，编辑器填满面板内容区。
- 优点：不改依赖；`Sheet` 的 `resizable` 可以让用户拖动调整。
- 缺点：面板保留边框与标题栏；不是真正覆盖整个窗口，但在窗口内占满。

**方案 M2：vendored `dialog.rs`（真正最大化）**
- 在 `Dialog` 上增加"最大化"模式：宽高取 `view_size`，去掉 `margin`，并把内容区设为 `size_full`。
- 优点：视觉上真正填满窗口。
- 缺点：第二处 vendored 依赖（gpui-component），升级成本更高；需要同时改 `dialog.rs` 的布局计算。

推荐 M1：功能满足"编辑器区域单独最大化显示"，且只增加一处依赖补丁（折叠占位）。

## 5. 测试策略

- 折叠占位：vendored `gpui-base` 中为绘制逻辑增加单元测试（占位文字存在于首行末尾、展开后消失、未设置占位时行为不变）。
- 项目侧：`format` 函数（生成占位文字）用纯函数测试。
- 目视：在运行应用中折叠 `tun` 块，确认显示 `tun: [...]`；确认最大化后编辑器填满可用区域。

## 6. 风险

- **补丁维护**：升级 gpui-kit 时必须重新合并 `element.rs` 的改动，并重跑折叠测试。
- **绘制位置**：占位文字可能与行内容重叠（长行、软换行），需要用实际长行测试。
- **Sheet 与弹窗的互斥**：当前运行时配置用 `Dialog`，改为 `Sheet` 需要确认关闭逻辑（`on_close` 与标志位）与已修复的"关闭后重新打开"问题保持一致。

## 7. 回退

- 删除 `vendor/gpui-base`、`Cargo.toml` 中的 `[patch.crates-io]` 段，恢复 `Cargo.lock`。
- 占位功能失效后，折叠行退回只显示首行（已有说明文字）。
