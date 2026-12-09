# 设计：内核服务的安装与卸载脚本（macOS）

## 变更点

- `uninstall_script`：`rm -f {installed}` 之后加分隔符 `; `，旧服务的部分照旧接在后面。
- `install_script`、`uninstall_script`、`remove_old_services`：`launchctl bootout system {label}`
  改成 `launchctl bootout system/{label}`（服务目标形式）。实测：标签单独一个参数返回
  `5: Input/output error` 且服务仍在运行；服务目标形式成功。
- 测试：两处断言改成新的写法；新增 `the_scripts_are_valid_shell`（用 `/bin/sh -n` 解析两条脚本，
  不执行）。

## 边界

只动 `#[cfg(target_os = "macos")]` 的三个脚本函数与它们的测试；Windows 的 `install` / `uninstall`
（计划任务）不碰。

## 数据流与状态

不变：`install` / `uninstall` 仍然把脚本交给 `osascript … with administrator privileges`。

## 错误与空状态

- `bootout` 失败（服务没在跑）时 `|| true` 兜底，与现在一致。
- 脚本无法解析时 shell 一行都不执行——这正是要修的。

## 测试策略

- `the_install_command_names_both_paths`、`the_uninstall_command_names_the_service`：断言新的 `bootout` 形式。
- 新增 `the_scripts_are_valid_shell`：`/bin/sh -n` 解析两条脚本。
- 四道门禁。
- 手动：装一次、卸一次（需要管理员密码，这个环境没有做）。
