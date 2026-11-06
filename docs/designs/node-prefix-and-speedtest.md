# 节点前缀与单节点测速设计

## 1. 组件边界

| 模块 | 职责 |
| --- | --- |
| `features/subscription_manager/store.rs` | `name_prefix` 列与迁移；保存前缀 |
| `features/subscription_manager/model.rs` | `Subscription.name_prefix`、`SubscriptionSettingsPatch.name_prefix` |
| `features/runtime_config/mod.rs` | 生成运行时 `proxies` 时应用前缀；前缀只改运行时名称 |
| `features/mihomo_controller/` | 读取 `runtime.yaml` 中的 controller 地址与密钥；调用 `GET /proxies/{name}/delay`；错误分类 |
| `app.rs` | 单节点测速任务、互斥、结果写入 `latency` |
| `pages/nodes.rs` | 点击延迟 Tag 触发测速；测试中状态 |
| `pages/subscriptions/` | 编辑页增加"节点前缀"输入 |

`mihomo_controller` 不依赖 `app.rs` 或 `pages`。`features/node_latency`（DNS 计时）保持不变，但节点页不再调用它。

## 2. 节点前缀

### 2.1 数据

- `subscriptions.name_prefix TEXT NOT NULL DEFAULT ''`，迁移 `user_version` 2 → 3。旧数据为空串，即不加前缀，行为不变。
- 前缀与订阅名称分开保存。订阅名称仍用于显示订阅 tab。

### 2.2 运行时名称

运行时节点名 = `name_prefix + 原节点名`。规则：

- 空前缀时名称不变。
- 前缀只在生成 `runtime.yaml` 时应用，订阅文件（`subscribes/*.yaml`）不改写。
- 前缀与原名之间不自动加分隔符。用户如需空格，自己在前缀末尾输入（例如 `HK `）。这样规则与"节点名称=前缀+原名"完全一致。

### 2.3 页面显示与测速键

节点页的卡片标题直接使用节点在内核中的名称，即运行时名称（前缀 + 原名），不再拼接订阅名。测速结果的键也使用运行时名称，因为 controller 只认识运行时名称。这样点击测速时请求的名称与核心中的名称一致。

因此 `NodeEntry` 增加 `runtime_name` 字段：`name_prefix + node`。`display_name()` 已移除，卡片标题使用 `runtime_name`。

### 2.4 自定义配置中的引用

用户在自定义配置里的代理组若引用旧节点名，前缀生效后会找不到节点。本次不自动改写用户配置。保存前缀时，若前缀非空，界面提示："自定义配置中引用这些节点的代理组需要改为新名称"。该提示只做说明，不做检测（检测需要解析用户配置，超出本次范围）。

## 3. 单节点测速（mihomo controller）

### 3.1 接口

来自 mihomo API 文档（`/proxies/proxies_name/delay`）：

- 请求：`GET {controller}/proxies/{name}/delay?url=...&timeout=5000`，名称需 URL 编码。
- 认证：若配置了 `secret`，请求头 `Authorization: Bearer <secret>`。
- 成功：`{"delay": N}`，N 为毫秒（`uint16`）。
- 失败：非 2xx 状态码。超时、连接失败、测试失败均为错误。

测试 URL：默认 `https://www.gstatic.com/generate_204`，与 mihomo 文档示例一致。超时 5000 ms。

### 3.2 controller 地址与密钥

从 `runtime.yaml` 读取：

- `external-controller`：默认 `127.0.0.1:9090`。若以 `0.0.0.0:` 开头，客户端改用 `127.0.0.1:` 端口。
- `secret`：空串表示无认证。

读取失败或字段格式不对：返回明确错误，不默认猜测。

### 3.3 错误分类

| 情况 | 显示 |
| --- | --- |
| 核心未运行（连接被拒） | 提示"请先启动核心"，Tag 红色 `error`，悬停说明 |
| 401/403 | "controller 密钥不正确" |
| 404 | "核心中没有该节点，可能需要重新生成运行时配置" |
| 其他非 2xx | 显示状态码 |
| 超时 | "测试超时" |
| 响应不是 `{"delay": N}` | "无法解析核心响应" |
| `delay == 0` | 视为失败，mihomo 以 0 表示不通 |

### 3.4 颜色与状态

沿用既有规则：`<100ms` 绿，`100–500ms` 橙，`>500ms` 红，失败红色 `error`。`Latency::Measured` 的 `via` 改为"经 mihomo 测速（{url}）"，`Latency::Failed` 的原因为上表中的文本。

## 4. 单节点测速的执行

- 页面每个延迟 Tag 被包裹在可点击的 `div` 中（`Tag` 本身没有 `id` 与 `on_click`）。点击后调用 `App::measure_node_speed(runtime_name)`。
- 互斥：`latency_running` 为真时（任何测试进行中）忽略新的单节点请求。点击后该节点的 Tag 显示"测试中"。
- 后台线程执行一次 `reqwest::blocking` 请求，结果通过 `mpsc::channel` 回传，与订阅任务同一模式。
- 测试按钮（页头）仍可用，行为改为对所有节点依次调用同一接口，并逐个回写。批量测试同样互斥。
- 结果只写入对应键，且只在该节点仍然存在时保存。

## 5. 数据与状态

- `SubscriptionListState.latency` 的键改为运行时名称。
- 新增 `latency_target: Option<String>`，记录当前正在测试的节点，用于显示"测试中"。

## 6. 测试策略

- 数据库：v2 旧库升级后 `name_prefix` 为空，已有测试保留并扩展。
- 运行时：前缀拼接；空前缀不变；前缀不改变订阅原名。
- controller：
  - URL 编码（含中文与空格的节点名）。
  - 认证头有无。
  - `external-controller` 解析：`127.0.0.1:9090`、`0.0.0.0:9090` 改写、缺失时的默认值。
  - 响应解析：`{"delay": 120}`、`delay: 0`、非法 JSON。
  - 错误分类：超时、连接失败（用未监听端口）、401、404，均用本地测试服务器模拟。
- 互斥与并发：同一时间只允许一个测试。
- 界面：`cargo check` 与 clippy 覆盖编译；交互需要用户在应用中确认。

## 7. 回退

将页面点击改回 DNS 计时（`features/node_latency` 仍保留），并删除 `features/mihomo_controller`。前缀列可保留（迁移不回退），但不再写入运行时名称即可。
