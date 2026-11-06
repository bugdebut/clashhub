# 计划：禁止 macOS AutoFill 辅助进程（已放弃）

状态：**已放弃**。补丁已撤回，结论见 `docs/decisions/0008-disable-macos-autofill.md`。

## 目标

在 macOS 上阻止 Yanet-Clash 启动 `com.apple.SafariPlatformSupport.Helper` 形式的 "AutoFill (Yanet-Clash)" 辅助进程。

## 验收标准（未达成）

1. 切换到包含输入框的页面后，不再出现新的 `AutoFill (Yanet-Clash)` 进程。**未达成。**
2. 输入框功能不回退。
3. 非 macOS 构建不受影响。
4. 门禁通过。**已通过（补丁撤回后重新验证，见下）。**

## 实际过程

- 初始假设：gpui-base 的 `set_text_content_type` 触发 AutoFill。调试日志显示 20 次调用均为 `content_type=None`，来源为 Settings 侧边栏搜索框。
- 实施：vendored `gpui-base 0.8.1` 到 `vendor/gpui-base`，`set_text_content_type` 改为 no-op，通过 `[patch.crates-io]` 生效。
- 结果：补丁生效（二进制中无 `NSTextContent`），但辅助进程仍然出现；用户确认仅切换到有输入框的界面即可触发，与焦点无关。
- 排除：`handle_input`（仅聚焦时）、`native_menu`（仅右键菜单打开时）。
- 决定：撤回补丁，记为已知限制（方案 3）。

## 撤回验证

- `Cargo.toml`、`Cargo.lock` 与补丁前备份逐字节一致。
- `vendor/` 已删除，`gpui-base` 解析为 crates.io 0.8.1。
- `gpui-component/src/input/content_type.rs` 哈希与原始值一致，无残留调试代码。
- `cargo fmt --check`：退出码 0
- `cargo check`：退出码 0
- `cargo clippy --all-targets --all-features -- -D warnings`：退出码 0
- `cargo test`：退出码 0，35 passed, 0 failed

## 后续

- 运行时 ObjC 消息追踪定位真实触发点（未执行）。
- 若找到触发点，再评估是否需要依赖补丁，并重新走技术变更流程。

---

# 附：settings.yaml 空覆盖读取错误修复（同期完成）

## 问题

Mihomo 配置页提示"读取自定义配置失败：mihomo configuration not found or not a mapping"。原因是保存时空覆盖被写为 `{}`，而读取端把 `{}` 视为无效配置。

## 变更

- `src/features/mihomo_config/mod.rs` 的 `mihomo_root`：当文档本身是空映射时返回空映射（无覆盖），其他缺失根键的情况仍报错。
- 新增回归测试 `empty_saved_overrides_load_without_error`，修复前失败，修复后通过。

## 验证

- 回归测试修复前失败（`persistence_error` 非空），修复后通过。
- `cargo test features::mihomo_config`：12 passed。
- 全量门禁结果同上。
- 运行验证：修复后的版本启动后，Mihomo 页面不再显示该提示。
