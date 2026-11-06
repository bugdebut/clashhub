# 节点卡片布局与信息显示设计

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `features/mihomo_controller/mod.rs` | 读取 `/providers/proxies`，解析节点的能力字段 `udp`、`xudp` | `reqwest`、`serde` |
| `features/subscription_manager/nodes.rs` | 协议名归一（`protocol_label`）、节点能力结构（`NodeCaps`）、订阅节点与内核节点的匹配（能力一起匹配） | `features/mihomo_controller::CoreProvider` |
| `features/subscription_manager/model.rs` | 保存内核上报的节点能力（按运行时名称） | `features::subscription_manager::nodes::NodeCaps` |
| `app.rs` | 把内核的答案写进状态 | `features/*` |
| `pages/components/node_card.rs` | 卡片布局：节点卡片与出口分组卡片 | `gpui_kit`、`App` 状态 |
| `pages/nodes.rs`、`pages/policy_groups/{groups,exits}.rs` | 渲染卡片 | `components::node_card` |

能力标签属于内核的事实，因此由 `features` 读、由 `pages` 画，卡片组件本身不读全局状态。

## 2. 状态归属

`SubscriptionListState` 新增：

- `node_caps: HashMap<String, NodeCaps>`：以节点的运行时名称为键，保存内核上报的 `udp`、`xudp`。只在核心应答后有值；内核未运行时为空，页面因此不显示能力标签。

延迟仍由 `latency` 保存，能力与之并列，都是「内核说过的事实」，重启后消失。

## 3. 数据流

```text
GET /providers/proxies
  → CoreProvider { proxies: [ProviderProxy { kind, udp, xudp, … }] }
  → match_core_nodes：订阅节点 ↔ 内核节点，能力一起带上
  → app：写入 subscriptions.node_caps[运行时名称]
  → 页面取 node_caps[名称]，交给卡片
```

协议名用订阅自己的 `type`（`vless`、`ss` …），与内核上报的类型（`Vless`、`Shadowsocks` …）都可以，归一函数 `protocol_label` 统一给出内核的写法。归一函数放在 `features`，因为「协议叫什么」是业务事实，不是页面事实。

## 4. 卡片布局

```text
┌──────────────────────────────────────┐
│ 白月光 - 🇦🇷 V阿根廷            402 ms│  名称（粗体、省略、悬停全名）+ 延迟
│ 白月光  [Vless] [UDP]                │  说明文字 + 标签
└──────────────────────────────────────┘
```

- 第一行：`justify_between`，名称 `min_w_0` + `truncate`，悬停用 HoverCard 显示全名；延迟在右侧。
- 第二行：说明文字（小字、弱化）与标签并排，标签之间有间距，长标签换行（`flex_wrap`）。
- 延迟不再用 Tag，而是着色的文字（成功绿、警告橙、危险红、弱化灰），点击仍然测速，悬停仍然显示详情。数值带 `ms` 单位，避免只看数字产生歧义。

节点卡片第二行：订阅名 + 协议标签 + `UDP` / `XUDP` 标签。

出口分组卡片第二行：当前激活的节点（没有则「未选择节点」）+ 分组类型标签。延迟属于当前激活的节点，点击测速测的是它。

## 5. 出口分组的当前节点

内核的 `GET /proxies` 里，代理组有 `now` 字段，指向它当前用的成员。出口分组在 `runtime.yaml` 里就是同名代理组，因此 `app.policy_groups.selections[分组名]` 就是它当前激活的节点。策略组的成员卡片与出口分组页的分组卡片都用这一份数据。

分组类型标签用 `GroupKind::label()`（手动选择 / 自动选择 / 自动回退 / 负载均衡），与页面其它地方一致。

## 6. 错误与空状态

- 内核未运行：没有能力标签；延迟是上次测速的结果，页面顶部已有「内核未启动」的提示。
- 节点类型未知：标签按内核原文显示，不猜协议。
- 出口分组没有激活节点：显示「未选择节点」，延迟显示「未测试」。

## 7. 测试策略

- 单元测试（纯函数）：
  - `protocol_label`：常见协议名与内核写法都归一到同一种写法；未知协议原样返回。
  - `match_core_nodes`：内核节点的能力（`udp`、`xudp`）随节点一起匹配上。
  - `parse_providers`：能力字段缺失时按 `false` 处理，字段存在时读出来。
- 界面：`cargo check` 与 clippy 覆盖编译；卡片布局与标签颜色需要用户在运行的应用里确认。

## 8. 回退

把 `node_card.rs` 恢复成原来的两参数卡片，`pages` 三处调用改回 `node_card(...)`，能力相关的字段留在 `features` 里不影响其他功能。
