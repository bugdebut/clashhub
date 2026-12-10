# 程序配置与系统代理的四处改动

## 目标
1. PAC 文件里的代理地址跟着内核的 `mixed-port` 走。
2. 系统代理页的「默认绕过」写进 PAC 文件（现在写进去的是旧的列表）。
3. 程序配置页在「更新后重启内核」上面加一个「更新后重载内核（reload）」开关，两者不能同时启用。
4. Windows 的开机自启动做成能用的（现在那个开关是灰的）。

## 依据
- 本机 `proxy.pac` 里只有 3 条绕过、端口是 7890；设置里的 `mixed-port` 是 7890，默认绕过有 6 条。
- `src/features/system_proxy/mod.rs:566` 的 Windows 分支只在「PAC 模式且系统代理开着」时写 PAC 文件，所以文件会过期。
- `src/config/default.yaml:29` 的默认绕过里有网段（`10.0.0.0/8` 等）；PAC 的 `shExpMatch` 只认主机名，Windows 的 `ProxyOverride` 也不认网段，所以这些条目从来不生效。
- `src/app.rs:1441`：运行时配置写完后已经会让内核重读一次，所以「重载」要作为开关才有意义。
- `src/pages/settings/application_settings.rs:50` 的开机自启动开关是灰的，`set_auto_launch` 标着 `dead_code`。

## 范围
| 改动 | 文件 |
| --- | --- |
| 代理地址跟随 mixed-port | `src/features/system_proxy/mod.rs`、`src/app.rs` |
| PAC 总是写入、绕过列表 | `src/features/system_proxy/mod.rs`、`src/config/default.yaml` |
| 重载开关与互斥 | `src/config/default.yaml`、`src/features/application_config/mod.rs`、`src/app.rs`、`src/pages/settings/application_settings.rs` |
| 开机自启动 | 新增 `src/features/auto_launch/`、`src/features/application_config/mod.rs`、`src/pages/settings/application_settings.rs`、`src/main.rs` |

## 步骤
1. 测试先行：地址跟着 mixed-port、默认绕过没有网段、PAC 带上全部绕过、重载与重启互斥、开机自启动的命令与路径。
2. 实现上面四条。
3. 门禁：fmt、check、test、clippy。
4. 重新构建，在 Windows 上目视确认。

## 风险
- 代理地址改了以后，系统代理守卫（`matches_settings`）要用同一个地址，否则守卫会跟程序自己打架。
- `mixed-port` 是 0（内核不开混合端口）时没有代理可指：这时用设置里的端口，并在说明里写清楚。
- 默认绕过去掉网段是行为变化：那些条目在 PAC 与 `ProxyOverride` 里从来不生效，但明说，不悄悄改。
- 两个开关互斥：改设置时保证只有一个开着；手改过的配置文件里两个都开着时，以「重载」为准（不断连接）。
- 开机自启动写 `HKCU\...\Run`，不需要管理员权限；可执行文件换了位置要在启动时把路径改回来。