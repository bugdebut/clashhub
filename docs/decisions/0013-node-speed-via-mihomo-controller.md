# 0013：单节点测速改用 mihomo controller 的 delay 接口

## 背景

ADR 0012 用 DNS 解析计时显示节点延迟。需求改为：每个节点可单独测速，并使用 mihomo 内置的测速接口。mihomo 文档中的 `GET /proxies/{name}/delay`（<https://wiki.metacubex.one/api/#proxiesproxies_namedelay>）让核心经该节点发起真实请求，测得的是节点的端到端延迟，而不是 DNS 延迟。

## 决策

1. 单节点延迟通过 controller 的 `GET /proxies/{name}/delay?url=...&timeout=5000` 获得，响应为 `{"delay": N}`（毫秒）。
2. 节点按**运行时名称**寻址（订阅前缀 + 原节点名），因为核心只认识运行时名称。
3. controller 地址与密钥从 `runtime.yaml` 读取（`external-controller`、`secret`），与核心启动时使用的配置一致。默认 `127.0.0.1:9090`，通配监听地址改经回环访问。
4. 测试 URL 使用 `https://www.gstatic.com/generate_204`，与 mihomo 文档示例一致。超时 5000 ms。
5. 同一时间只允许一个测试（页头批量测试与单节点测试共用同一互斥）。
6. 使用已有的 `reqwest`（blocking）调用，不新增依赖。
7. 结果只保存在内存中。
8. 本决策取代 ADR 0012 中节点延迟的数据来源。DNS 解析计时代码保留在 `features/node_latency`，但页面不再调用，留作后续用途。

> **状态更新（2026-11-01）**：批量测速改由代理合集的 healthcheck 接口完成（ADR 0018），`features/node_latency` 里的 DNS 解析计时实现已删除，只保留延迟结果类型 `Latency`、`Band` 与 `band()`。

## 候选方案

- **保留 DNS 计时**：不依赖核心运行，但测的是 DNS 而非节点，与需求不符。
- **TCP 连接计时**：不经过代理协议，同样不反映节点真实可用性。
- **mihomo delay 接口（采用）**：由核心完成真实测试，结果与 mihomo 面板一致，且不需要自己实现协议。代价是核心必须运行。

## 后果

- 核心未运行时，测速无法进行。界面会显示"核心未运行，请先启动核心"，不伪造结果。
- 测速会经节点访问测试 URL，消耗少量流量。
- 密钥不正确时显示明确错误。
- 使用真实测速结果后，ADR 0012 中"DNS 延迟"的表述不再适用于节点页。

## 风险

- controller 的 `delay` 为 mihomo 的接口，版本变化时需确认字段不变。响应不符合 `{"delay": N}` 时显示"无法解析核心响应"，不静默。
- `delay: 0` 视为不可达。

## 回退

将 `pages/nodes.rs` 的点击处理改回 DNS 计时（`features/node_latency` 仍保留），或删除 `features/mihomo_controller`。
