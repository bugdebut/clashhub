# 0010：vendored gpui-base，在折叠首行末尾绘制占位文字

## 背景

运行时配置查看器需要在折叠的代码块首行末尾显示占位文字（例如折叠 `tun` 块时显示 `tun: [...]`），避免用户误以为只有一行。

gpui-base 0.8.1 的 FoldMap 只投影隐藏行，首行原样显示，没有占位渲染，且行布局类型（`InputLine`、`InlineFragment`）为 `pub(crate)`，外部无法追加内容。行内 token 机制（`install_token_presentation`）标注为 `#[doc(hidden)]` 且不适用于行尾追加。因此无法通过公开接口实现。

## 决策

1. 把 `gpui-base 0.8.1` 完整复制到 `vendor/gpui-base/`，并在 `Cargo.toml` 中用 `[patch.crates-io]` 指向它。
2. 只允许以下改动，不做其它修改：
   - `src/input/base/element.rs`：在绘制可见行之后，对折叠首行（且只有一个换行段）于行尾绘制占位文字。占位文字为 `EditorStyle` 无关的可选字符串，默认不绘制，行为与原版一致。
   - `src/input/editor/...` 中的编辑器状态：增加可选的占位文字回调（`fold_placeholder`），由调用方设置；未设置时不绘制。
3. 占位文字的字体与颜色与行号一致（`style.font()` 与 `muted_foreground`）。
4. 不修改 gpui-component 与 gpui-kit 的源码。

## 候选方案与后果

- **不改依赖，只加说明文字**：已实施（B 方案），不满足用户要求的 `tun: [...]`。
- **通过 token 机制实现**：`#[doc(hidden)]` 且不能在行尾追加，不采用。
- **fork gpui-component**：范围更大，维护更重，不采用。
- **采用本决策**：获得所需效果，代价是每次升级 gpui-kit 都要重新合并这两处改动，并重跑折叠相关测试。

已知限制：占位只在折叠行未发生软换行时绘制。换行的折叠行先不显示占位，这一点需要在验收中说明。

## 验证

- 补丁前后对比：未设置占位回调时，`element.rs` 的绘制结果不变（由既有 gpui-base 测试覆盖）。
- 为占位绘制增加单元测试：折叠首行存在占位、展开后消失、未设置回调时无占位。
- 运行应用：折叠 `tun` 块显示 `tun: [...]`，展开后消失。

## 回退

删除 `vendor/gpui-base`，移除 `Cargo.toml` 中的 `[patch.crates-io]` 段，恢复 `Cargo.lock`。查看器退回只显示首行与说明文字。

## 维护

- 升级 gpui-kit 时，重新把 `vendor/gpui-base` 与新版本 diff，合并这两处改动，并确认上述测试仍通过。
- 本补丁属于第三方源码的修改，许可证为 Apache-2.0，保留原 `LICENSE-APACHE` 与版权声明。

## 关联

- `docs/designs/runtime-config-viewer-fold-and-maximize.md`
- `docs/plans/runtime-config-viewer.md`
- `docs/decisions/0008-disable-macos-autofill.md`（同类 vendored 补丁，已撤回，教训：先确认触发点再改依赖）
