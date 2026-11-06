# 节点卡片布局与信息显示

日期：2026-11-05

## 目标

节点卡片（节点页、出口分组成员、策略组成员共用）改用代理客户端常用的两行布局：

1. 第一行：名称（左，粗体，超长省略，悬停显示全名）+ 延迟（右，按快慢着色）。
2. 第二行：说明文字 + 协议标签（Tag）。

卡片有两种形态：

- **节点**：第二行显示订阅名 + 协议标签（如 `Vless`、`Shadowsocks`）+ 能力标签（`UDP`、`XUDP`）。
- **出口分组**：第二行显示该分组当前激活的节点 + 分组类型标签（如 `手动选择`、`自动选择`）。

## 验收标准

- 节点卡片第一行右侧是延迟数值（绿色 < 100 ms、橙色 100–500 ms、红色 > 500 ms、失败为红色 `error`、未测试为灰色 `未测试`、测试中为 `测试中…`），点击仍然触发该节点的测速，悬停仍然显示测速来源或失败原因。
- 节点卡片的协议标签取自节点自身（订阅里的 `type`）或内核上报的类型，统一显示为内核的写法（`vless` → `Vless`，`ss` → `Shadowsocks`）。
- `UDP` / `XUDP` 标签只在内核说该节点支持时出现；内核未运行时不出现（不猜测）。
- 出口分组卡片（策略组成员里的出口分组）第二行显示分组当前激活的节点（内核的 `/proxies` 的 `now`）与分组类型；分组没有激活节点时显示「未选择节点」。
- 出口分组页（`page.policy_groups` 的出口分组标签页）的分组卡片额外显示当前激活的节点。
- 卡片宽度、列数、悬停全名等既有行为不变。

## 影响范围

- 页面：`page.nodes`（`src/pages/nodes.rs`）、`page.policy_groups`（`src/pages/policy_groups/groups.rs`、`src/pages/policy_groups/exits.rs`）。
- 组件：`src/pages/components/node_card.rs`（节点卡片与出口分组卡片）。
- 功能：`src/features/mihomo_controller/mod.rs`（读取节点的能力标签）、`src/features/subscription_manager/nodes.rs`（协议名、能力、匹配）、`src/features/subscription_manager/model.rs`（能力状态）。
- 状态：`src/app.rs`（保存内核上报的节点能力）。
- 文档：`docs/ui-map.md`、`README.md`。

## 依赖与技术栈

不新增 crate。能力标签（UDP/XUDP）取自 mihomo `GET /providers/proxies` 返回的节点字段 `udp`、`xudp`，与 mihomo 自身的 `adapter.Proxy.MarshalJSON` 一致。

## 实施步骤

1. `mihomo_controller`：读取节点的能力字段。
2. `subscription_manager::nodes`：协议名归一、节点能力结构、匹配时带上能力。
3. `app.rs`：把内核上报的能力按运行时名称存起来。
4. `node_card.rs`：重写卡片布局，新增出口分组卡片。
5. 页面：节点页、策略组、出口分组三处改用新卡片。
6. 文档与测试门禁。

## 风险与限制

- 能力标签依赖内核在线；内核未启动时节点卡片没有 UDP/XUDP 标签，延迟仍是上次测速的结果。
- 协议名归一只覆盖常见的协议名；未知的协议按内核原文显示，不猜。
- 出口分组的「当前激活节点」只对已经成为内核代理组的分组有值；分组没有匹配节点时内核不会生成它。

## 实施记录（2026-11-05）

- 内核读取：`ProviderProxy` 增加 `udp`、`xudp`，由 `/providers/proxies` 的节点字段读出，字段缺失按 `false` 处理。
- 数据层：`subscription_manager::nodes` 增加 `NodeCaps`（`udp`、`xudp`）、`protocol_label`（把 `vless` / `Vless` 一类写法归一）与 `caps_by_runtime_name`。
- 状态：`SubscriptionListState` 增加 `node_caps`（按运行时名称），由 `app.rs` 的 `apply_core_providers` 在内核应答后写入，内核没应答时清空。
- 卡片：`components/node_card.rs` 重写为两行布局（第一行名称 + 右侧延迟，第二行说明文字 + 标签）；新增 `node_card`（节点：订阅名 + 协议标签 + `UDP`/`XUDP`）与 `group_card`（出口分组：当前节点 + 分组类型标签，延迟属于当前节点）；延迟改为着色的文字，保留点击测速与悬停详情。
- 页面：节点页、策略组成员、出口分组成员改用新卡片；出口分组页的分组卡片与内置兜底卡片增加「当前节点」一行（取内核 `/proxies` 的 `now`）。
- 测试门禁：`cargo fmt --check` 通过；`cargo check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 353 个通过（新增 4 个：协议名归一 2 个、能力读取 2 个）。
- 未验证：卡片布局、标签配色与「当前节点」行的实际效果需要用户在运行的应用里确认。

