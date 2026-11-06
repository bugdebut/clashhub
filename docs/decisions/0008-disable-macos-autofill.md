# 0008：尝试通过 vendored gpui-base 禁止 macOS AutoFill 辅助进程（已撤回）

状态：**已撤回**。补丁已移除，依赖恢复为 crates.io 的 `gpui-base 0.8.1`。本文记录尝试过程与结论，供后续排查参考。

## 背景

在 macOS 上启动 Yanet-Clash 并切换到包含输入框的页面（如 `page.mihomo`）时，系统会为应用启动 `com.apple.SafariPlatformSupport.Helper` 形式的 AutoFill 辅助进程，LaunchServices 中显示为 `AutoFill (Yanet-Clash)`。

调试时的初步结论是：gpui-component 的输入框渲染时调用 `sync_native_content_type`，进而调用 gpui-base 的 `set_text_content_type`，给 NSView 挂上 `NSTextContent` 协议，从而触发 AutoFill。

## 尝试与结果

1. 在 gpui-base 的 macOS `set_text_content_type` 中加入 no-op，并通过 `[patch.crates-io]` 指向 `vendor/gpui-base`。编译、fmt、clippy 均通过。
2. 运行验证：补丁版本启动后，切换到包含输入框的页面，仍然出现 `AutoFill (Yanet-Clash)` 辅助进程。调试二进制中已不含 `NSTextContent` 字符串，说明补丁确实生效，但辅助进程并非由该路径触发。
3. 进一步排查：
   - 焦点注册 `handle_input` 只在输入框聚焦时执行，不是触发源。
   - 原生右键菜单 `native_menu` 只在菜单打开时构建，不是触发源。
   - 用户确认：未聚焦、仅切换到有输入框的界面即会出现，因此问题与焦点无关。
4. 未能定位到具体的 macOS 调用。进一步定位需要运行时 ObjC 消息追踪或系统级诊断，尚未执行。

## 决策

撤回 vendored 补丁，不保留无效的依赖改动。AutoFill 辅助进程记为已知限制，等待后续更有针对性的排查（运行时追踪）。

## 后果

- `Cargo.toml` 与 `Cargo.lock` 恢复到补丁前的状态；`vendor/` 已删除。
- macOS 上切换到包含输入框的页面仍会出现该辅助进程，这是已知行为，不影响应用功能。
- 本决策不改变输入框的功能或 UI 行为。

## 后续排查建议

- 用 `sample` 或 `dtrace` 在切换页面时记录 Yanet 进程的 ObjC 调用，找出触发辅助进程的调用栈。
- 若要再次尝试补丁，需要先确认触发点，并同时评估 IME 与密码管理器功能的影响。

## 关联

- `docs/plans/macos-disable-autofill-helper.md`
- 相关修复（非本决策）：`settings.yaml` 空覆盖读取错误，见 `src/features/mihomo_config/mod.rs` 与测试 `empty_saved_overrides_load_without_error`。
