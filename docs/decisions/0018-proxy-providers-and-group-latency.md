# 0018：按订阅生成代理合集，按合集批量测速

## 背景

节点页的节点来自订阅，测速分两种：点击单个节点的延迟 Tag 走内核的 `GET /proxies/{name}/delay`；页头的"测试延迟"按钮原先逐个节点做 DNS 解析计时（ADR 0012）。

需求改为：

1. 节点延迟 Tag 改用 soft 风格，文字更易读。
2. 按订阅来源把节点归集为 `proxy-providers`，一个订阅一个合集，合集名即订阅名。
3. 全局"测试延迟"按钮按代理合集批量测试；选择"全部"时对每个合集调用 `GET /providers/proxies/{name}/healthcheck`，并更新测试结果。

## 内核行为（用 v1.19.32 实测）

| 事项 | 结论 |
| --- | --- |
| `proxy-providers.<名>.type: inline` + `payload` | 可用，合集出现在 `GET /providers/proxies` |
| 合集里的节点是否出现在 `GET /proxies` | **不出现**，只有被 `proxy-groups` 的 `use:` 引用才会出现 |
| `GET /providers/proxies/{名}/healthcheck` | 204；同步测完合集里所有节点（10 并发），结果写进各节点的 `history` 与 `alive` |
| `health-check.enable: false` + `url` | 后台不测速，手动调用 healthcheck 仍按该 `url` 测速 |

实测 104 个节点的合集一次批量测速约 18 秒。

## 决策

1. 运行时配置里，订阅节点不再写进顶层 `proxies`，而是写进 `proxy-providers.<订阅名>.payload`（`type: inline`）。顶层 `proxies` 只保留用户在 Mihomo 配置页自己写的节点。节点前缀照旧生效。
2. 每个合集带 `health-check`：`enable: false`、`url` 与 `timeout` 取自程序配置的测速设置。`enable` 必须为 `false`，否则内核会按 `interval`（默认 300 秒）后台测速并消耗流量；手动接口仍会按 `url` 测速。
3. 节点列表改从 `GET /providers/proxies` 取，按订阅名匹配到合集。原因是内核不把合集里的节点放进 `/proxies`。合集整体缺失时报"请重启内核"。
4. 页头"测试延迟"按钮：对当前选择的合集逐个调用 `GET /providers/proxies/{名}/healthcheck`，再读 `GET /providers/proxies` 取回结果。选"全部"时测所有合集，选某个订阅时只测该合集。
5. 批量测速的请求超时按节点数推算：内核 10 并发，每轮最多 `timeout`，因此超时为 `节点数 / 10 × timeout + 30 秒`。
6. 测速成功的节点显示延迟，失败的节点显示红色 `error` 与"节点不可达"。结果按运行时名合并进已有结果，不清空其他合集的结果。
7. 单节点测速（点击 Tag）保持 `GET /proxies/{name}/delay` 不变。
8. 延迟 Tag 用 soft 风格：状态色 16% 透明度作底、同色作文字、36% 透明度作边框。`gpui-component` 的 `Tag` 没有 soft 变体，用 `Tag::custom` 自绘。
9. `features/node_latency` 的 DNS 解析计时实现删除：该功能已被内核的 delay 接口（ADR 0013）与合集 healthcheck 取代，模块只保留延迟结果类型 `Latency`、`Band` 与 `band()`。

## 候选方案

- **继续把订阅节点写进顶层 `proxies`**：节点列表可以继续用 `/proxies`，但无法按订阅归集，也没有可以整体测速的合集。
- **每个订阅写一个 provider 文件（`type: file`）**：可行，但要多维护一份文件并处理清理；`type: inline` 直接把节点写进运行时配置，行为一致且少一份状态。
- **`health-check.enable: true`**：内核会每 5 分钟后台测一次，消耗流量且与应用的手动测速重复。
- **批量测速仍逐个节点调 delay 接口**：请求数等于节点数，104 个节点要 104 次往返；合集 healthcheck 一次请求即可。
- **保留 DNS 计时作为批量测速**：DNS 延迟不是节点的真实延迟，ADR 0013 已经放弃这种口径。

## 后果

- 节点列表与批量测速都依赖内核里的合集，因此改名或改前缀后需要重启内核，节点页会提示"代理合集不在内核中"。
- 批量测速期间界面显示"测试中…"，节点多时可能需要几十秒。
- 运行时配置变大（节点仍在配置里，只是换了位置）。
- 用户自己写的节点仍走顶层 `proxies`，不参与合集测速。

## 风险

- 内核的 `healthcheck` 接口是同步的，节点全部超时时一次批量测速可能持续到推算出的超时上限。
- 合集名即订阅名：两个启用的订阅同名时只保留第一个，并给出警告。

## 回退

把 `runtime_config::build_runtime` 改回把订阅节点写进顶层 `proxies`，节点列表改回 `GET /proxies`，批量测速改回逐个节点调用 delay 接口即可。
