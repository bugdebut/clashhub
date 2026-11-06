# 节点数据来自内核设计

## 1. 数据流

```text
进入节点页
  ├─ 核心未运行（CoreRunState 非 Running，或 controller 连接被拒）
  │     → 状态 NotRunning："内核未启动"，不显示列表
  └─ 核心运行
        ├─ 后台线程：GET /proxies（带 Bearer 密钥）
        │     → 解析为 CoreNode 列表（过滤组与内置项）
        ├─ 与订阅 YAML 对齐（按运行时名称）
        │     → 每个节点得到所属订阅名，用于 tab 分组
        └─ 状态 Ready(nodes) 或 Failed(原因)
```

节点页不再从订阅文件生成列表。订阅文件只提供"节点属于哪个订阅"这一信息。

## 2. 节点过滤

`/proxies` 返回所有代理与策略组。节点页只保留**属于订阅的代理**：

- 名称必须出现在订阅 YAML 的运行时名称集合中（前缀 + 原名）。这是唯一规则，不依赖类型名。
- 因此策略组、`DIRECT`、`REJECT`、`GLOBAL` 以及用户自定义配置中的代理都不会被列出。用户自定义代理不属于任何订阅，无法放入 tab，本次不显示。

被过滤掉的数量不展示；不属于订阅的节点不报错。

## 3. 与订阅对齐

- 订阅 YAML 提供 `runtime_name → 订阅名、原节点名、类型、服务器`。
- 对核心中的每个节点，若其名称在该映射中，则取得订阅归属与类型。
- 核心中存在、但订阅中没有的名称：不显示（同上）。
- 订阅中存在、但核心中没有的名称：不显示，并在页面顶部提示"有 N 个订阅节点未在内核中找到，可能需要重新生成运行时配置"。这是唯一需要提示的不一致。

## 4. 状态模型

```text
enum NodeSource {
    Idle,                      // 尚未拉取（进入页面前）
    Loading,                   // 拉取中
    NotRunning,                // 核心未运行 → "内核未启动"
    Failed(String),            // 接口错误，附原因
    Ready {
        nodes: Vec<CoreNode>,  // 已对齐、已过滤
        missing: usize,        // 订阅中有、核心中没有的数量
    },
}
```

`SubscriptionListState` 用 `node_source: NodeSource` 取代原来的 `nodes` 与 `node_problems`。`node_problems` 中关于订阅 YAML 无法读取的信息仍保留，作为 `Failed` 之外的提示。

## 5. 页面状态

| 状态 | 显示 |
| --- | --- |
| Idle / Loading | 加载中（Spinner 或文字） |
| NotRunning | "内核未启动"，说明"启动内核后即可查看节点"，并保留"启动内核"按钮（调用 `start_core`） |
| Failed | 错误说明，附原因（例如"controller 密钥不正确"） |
| Ready，节点为空 | 空状态："内核中没有订阅节点" |
| Ready，有节点 | 原有卡片、tab、排序 |

`Ready` 时若 `missing > 0`，在页面顶部显示警告条。

## 6. 核心未运行的判定

以 controller 请求为准，而不是只看 `CoreRunState`。原因：进程可能仍在，但 controller 未就绪。判定顺序：

1. 若 `CoreRunState` 为 `Running` 且 controller 请求成功 → Ready。
2. 请求返回连接被拒（`CoreNotRunning`）→ NotRunning。
3. 其他错误 → Failed。

## 7. controller 客户端

`features/mihomo_controller` 增加：

- `fetch_proxies(controller) -> Result<Vec<CoreProxy>, ProxiesError>`：`GET {base}/proxies`，解析 `proxies` 对象。
- `CoreProxy { name, kind, history_delay: Option<u64> }`：保留 `name`、`type`，以及 `history` 最新一条的 `delay`（用于显示已有测速结果，可选）。
- 响应解析只接受 `proxies` 为对象的结构；缺失或类型不符时返回 `BadResponse`，不静默为空列表。

错误复用 `DelayError` 的分类（`CoreNotRunning`、`Unauthorized`、`Timeout`、`Status`、`BadResponse`）。

## 8. 状态更新时机

- 进入节点页：拉取一次。
- 完成单节点测速或批量测速后：不重新拉取列表，只更新延迟。
- 刷新按钮：本次不加。以进入页面为刷新时机，避免额外控件。
- 启动或停止核心后：不自动重新拉取。页面的提示说明切换到其他页面再返回即可重新读取，与 ADR 0014 一致。

## 9. 测试策略

- `/proxies` 解析：正常对象；空对象；缺失 `proxies`；类型错误；`history` 为空。
- 过滤：策略组、`DIRECT`、`REJECT`、`GLOBAL` 被排除；用户自定义代理被排除；订阅节点保留。
- 对齐：前缀名匹配；`missing` 计数；订阅归属正确。
- 状态：Loading、NotRunning、Failed、Ready 的转换由纯函数决定，可测试。
- 本地 HTTP 服务器：返回 `/proxies` 样例，验证端到端解析与密钥头；未监听端口验证 NotRunning。

## 10. 回退

将 `NodeSource` 的数据来源改回订阅 YAML（`list_enabled_nodes` 仍保留），并恢复原状态字段。
