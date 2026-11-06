# 代理合集与按合集批量测速设计

日期：2026-11-01

## 1. 内核行为（用真实内核验证）

mihomo v1.19.32，本机 `runtime.yaml`：

| 事项 | 结论 |
| --- | --- |
| `proxy-providers.<name>.type: inline` + `payload` | 可用，合集出现在 `GET /providers/proxies` |
| 合集里的节点是否出现在 `GET /proxies` | **不出现**（只有被 `proxy-groups` 的 `use:` 引用才会出现） |
| `GET /providers/proxies/{name}` | 返回 `{name, type, vehicleType, proxies:[{name,type,history,alive}], testUrl, expectedStatus, updatedAt}` |
| `GET /providers/proxies/{name}/healthcheck` | 返回 204；同步测完合集里所有节点，结果写进各节点的 `history` 与 `alive` |
| `health-check.enable: false` + `url` | 后台不测速，但手动调用 healthcheck 仍按该 `url` 测速 |

因此：节点列表必须改用 `/providers/proxies`，批量测速用合集的 healthcheck 接口。

## 2. 运行时配置

```yaml
proxy-providers:
  白月光:
    type: inline
    payload:
      - name: HK 01        # 已加订阅前缀
        type: vless
        ...
    health-check:
      enable: false        # 只手动触发，不产生后台流量
      url: https://www.gstatic.com/generate_204
      timeout: 5000
```

- 顶层 `proxies` 只保留用户在 Mihomo 配置页自己写的节点。
- 订阅的 `dns.proxy-server-nameserver` 与 `proxy-server-nameserver-policy` 仍按原规则合并。
- 合集名即订阅名；两个启用的订阅同名时保留第一个并给出警告。
- 没有节点的订阅不生成合集，并给出警告。
- `health-check` 的 `url` 与 `timeout` 取自程序配置的测速设置，因此保存测速设置后要重新生成运行时配置。

## 3. 接口（`features/mihomo_controller`）

```rust
pub struct ProviderProxy { pub name: String, pub kind: String, pub delay: Option<u64>, pub alive: bool }
pub struct CoreProvider { pub name: String, pub proxies: Vec<ProviderProxy> }

pub fn fetch_providers(controller: &Controller) -> Result<Vec<CoreProvider>, DelayError>
pub fn healthcheck_provider(controller: &Controller, name: &str, request_timeout: Duration) -> Result<(), DelayError>
```

- `delay` 取 `history` 最后一条的 `delay`，为 0 时视为没有结果。
- `alive` 缺省为 `true`。
- `healthcheck_provider` 需要较长的请求超时：内核 10 并发地测，最坏耗时约为 `节点数 / 10 × 超时`，由调用方按节点数推算。

## 4. 节点列表

`nodes.rs` 的匹配从"内核的 `/proxies`"改为"内核的代理合集"：

- 合集名 = 订阅名；节点运行时名 = 合集里的节点名。
- 订阅节点在合集里找不到 → 计入 `missing`。
- 整个合集在内核里找不到 → 该订阅的所有节点都算缺失，并报告"需要重启内核"。

## 5. 批量测速

页面顶部的"测试延迟"按钮：

1. 取当前选择的合集：`全部` → 所有合集；某个订阅 → 该合集。
2. 后台线程依次调用 `GET /providers/proxies/{name}/healthcheck`。
3. 全部完成后调用 `GET /providers/proxies` 读取结果。
4. 有延迟的节点 → `Latency::Measured`；`alive` 为假或没有延迟 → `Latency::Failed("节点不可达")`。
5. 结果写回 `subscriptions.latency`，页面刷新。

单节点测速（点击 Tag）保持 `GET /proxies/{name}/delay` 不变。

## 6. 软色 Tag

`gpui-component` 的 `Tag` 没有 soft 变体，用 `Tag::custom` 自绘：

- 背景：状态色 15% 透明度（压在卡片背景上）。
- 文字：状态色本身。
- 边框：状态色 35% 透明度。

成功/中等/慢/失败分别用 `success` / `warning` / `danger`；未测试用 `muted_foreground`。

## 7. 被取代的实现

`features/node_latency` 里的 DNS 解析计时（ADR 0012）不再被任何入口调用：批量测速改由内核的合集 healthcheck 完成，单节点测速由内核的 delay 接口完成（ADR 0013）。该模块收缩为只保留延迟结果类型 `Latency`、`Band` 与 `band()`，DNS 计时实现删除，ADR 0012 标注状态。
