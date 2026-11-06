# 节点数据来自内核

日期：2026-11-01

## 目标

1. 节点页的节点列表来自 mihomo 的 `GET /proxies`（代理信息接口）。
2. 内核未启动时，节点页显示"内核未启动"，不显示节点。

## 验收标准

- 核心运行时，节点页列出的节点与 `/proxies` 中的真实节点一一对应。
- 列表不包含策略组（`Selector`、`URLTest`、`Fallback`、`LoadBalance`）和内置项（`DIRECT`、`REJECT`、`GLOBAL`）。
- 核心未运行时，节点页显示"内核未启动"，并给出启动入口或提示；不显示旧数据，不回退到读取订阅文件。
- 核心运行但接口失败（密钥错误、超时、响应异常）时，显示具体原因，不显示空列表冒充无节点。
- 每个节点的卡片仍显示延迟 Tag、支持单节点测速与排序，行为不变。
- 节点按订阅分组的 tab 保留：分组依据是节点所属的订阅，而非 `/proxies` 的顺序。

## 影响范围

- 数据：`features/mihomo_controller` 增加 `/proxies` 获取与解析。
- 节点：`features/subscription_manager/nodes.rs` 保留订阅 YAML 解析，用于确定每个节点属于哪个订阅（tab 分组）。
- 应用状态：`app.rs` 的 `refresh_nodes` 改为异步拉取；`SubscriptionListState` 增加核心节点状态。
- 页面：`pages/nodes.rs` 增加"内核未启动"与接口错误的状态。
- 文档：`docs/ui-map.md`、`docs/architecture.md`、ADR 0014。

## 风险

- 节点名称必须与运行时名称一致才能对应。前缀改变后未重新生成运行时配置时，核心中是旧名称，页面会显示为缺失。需要明确提示。
- 页面进入时需要一次网络请求。请求放在后台线程，避免阻塞 UI。
- 订阅 YAML 与核心节点可能不同步（订阅已更新但未重新生成配置）。以核心为准显示，缺失的节点需要说明。

## 实施步骤

1. controller 客户端：`GET /proxies` 解析，过滤组与内置项，返回节点列表与每个节点的类型和延迟历史。
2. 按运行时名称将核心节点与订阅节点对齐，得到每个节点所属的订阅。
3. app：进入节点页时后台拉取；核心未运行直接给出"内核未启动"状态。
4. 页面：三种状态（未启动、接口错误、正常列表）。
5. 测试与文档。

## 实施记录（2026-11-01）

- controller：`fetch_proxies` 与 `parse_proxies`；`CoreProxy` 保留名称、类型与最新延迟。
- 过滤与对齐：`match_core_nodes`，仅保留运行时名称匹配的订阅节点，并统计缺失数量。
- 状态：`NodeSource`（Idle / Loading / NotRunning / Failed / Ready），取代原 `nodes` 字段。
- app：`refresh_nodes` 后台拉取；`node_source_from_core` 纯函数映射状态。
- 页面：内核未启动（含启动按钮）、加载中、接口错误、正常列表；缺失提示条。
- 测试门禁：`cargo fmt --check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 155 个通过。
- 注意：`app.rs` 的测试模块不能 `use super::*`，否则 `gpui_kit::*` 中的 `test` 宏会递归展开。改为显式导入。
- 未验证：真实内核下的列表显示与界面状态切换，需要用户在运行中的应用里确认。
- 卡片标题：改为直接显示内核中的节点名称（运行时名称），不再拼接订阅名；移除 `display_name()`。
- 测试门禁（本次）：`cargo fmt --check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 154 个通过。
