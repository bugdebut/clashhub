# 改 mihomo 配置不再每次要密码

## 规划

**为什么**

用户报告：每次修改 mihomo 配置都要输入密码。

原因：`MihomoSettings` 每次保存都调用 `system_proxy::refresh()`，它只要内核在跑就无条件执行
`apply_from_settings`。macOS 上这一步对每个网络服务跑 `networksetup`，必须管理员权限
（`osascript … with administrator privileges`），所以每次改配置都弹一次密码——哪怕系统代理本来就是关的、
或者端口根本没变。项目里已经有「系统是不是设置要的样子」的检查 `matches_settings`（代理守卫在用），
这条路径没有用它。

而且这个检查本身在 macOS 的固定模式下有毛病：`let enabled = text.contains("Enabled: Yes")` 遮蔽了传入的
「想要的开关状态」，随后的比较两边是同一个表达式，永远相等——「设置要关、系统还开着」和「设置要开、系统没开」
都判断不出来。

**目标**

改 mihomo 配置时，只有系统代理真的需要变（开关、地址、端口与系统不一致）才动系统、才要密码。

**不做的事**

- 不改用户主动切换系统代理开关、地址、模式时的行为：那时照旧动系统。
- 不比较绕过列表（改它走的是设置页自己的路径，照旧立即应用）。
- 不换用别的方式设置系统代理（macOS 上 `networksetup` 本来就需要管理员权限）。

**验收标准**

1. `system_proxy::refresh` 先用 `matches_settings` 判断，一致就不再应用。
2. `macos::matches` 的固定模式比较系统与设置要的开关状态。
3. 四道门禁通过（clippy 在 dev 上原本就红，见结果）。

**影响面**

- `src/features/system_proxy/mod.rs` 的 `refresh` 与 `macos::matches`。
  `refresh` 的调用者：改 mihomo 配置、内核启动后、订阅更新后；`matches` 的调用者：代理守卫与 `refresh`。

**回退**

还原这两个函数即可。

## 结果（2026-12-10，macOS arm64）

- `refresh`：内核在跑且 `matches_settings` 说不一致时才应用；一致就只重写 PAC 文件。
- `macos::matches`：固定模式下先比开关状态，再在开着时比地址与端口。
- 门禁：`cargo fmt --check` 通过、`cargo check --all-targets` 通过、`cargo test` 715 通过 0 失败 1 忽略；
  `cargo clippy --all-targets --all-features -- -D warnings` **失败**，原因是 dev 上原有的
  `src/features/auto_launch/mod.rs` 里两个未使用的项（`VALUE_NAME`、`login_command`），与这次改动无关。
- 未运行：真的改一次配置看是否还弹密码（这台机器上改系统代理需要管理员密码）。
