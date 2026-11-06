# 节点前缀与单节点测速

日期：2026-11-01

## 目标

1. 每个订阅可设置节点前缀。保存配置时，运行时的节点名称 = 节点前缀 + 原节点名称。
2. 节点页增加单节点测速：点击延迟 Tag 即可测试该节点。
3. 测速使用 mihomo 内置接口 `GET /proxies/{name}/delay`（<https://wiki.metacubex.one/api/#proxiesproxies_namedelay>），不再用 DNS 解析计时。

## 验收标准

- 订阅编辑页可填写节点前缀，留空表示不加前缀。
- 保存后 `runtime.yaml` 中该订阅节点名称为 `前缀 + 原名`。订阅数据库中的原名不改变。
- 节点页显示的节点名与运行时名称一致（包含前缀），便于和测速结果对应。
- 点击节点的延迟 Tag 触发该节点测速；测试中显示"测试中"，完成后更新 Tag。
- 测速结果颜色规则不变：`<100ms` 绿，`100–500ms` 橙，`>500ms` 红；失败显示红色 `error`，悬停显示原因。
- 核心未运行时，点击测速给出明确提示（"请先启动核心"），不静默失败，不伪造结果。
- 同一时间只测试一个节点，避免并发请求把 controller 打满。

## 影响范围

- 数据：`subscription_manager/store.rs` 增加 `name_prefix` 列，数据库 `user_version` 2 → 3。
- 运行时：`runtime_config/mod.rs` 生成 `proxies` 时应用前缀。
- 节点：`subscription_manager/nodes.rs` 的显示名与测速键采用运行时名称。
- 测速：`features/node_latency/` 增加 controller 测速调用；`app.rs` 增加单节点任务。
- 页面：`pages/nodes.rs` 测速交互；`pages/subscriptions/` 编辑页增加前缀输入。
- 文档：`docs/ui-map.md`、`docs/architecture.md`、ADR 0013（取代 ADR 0012 的测速方式）。

## 依赖

- 不新增 crate。使用已有的 `reqwest`（blocking）调用 controller。
- 若 controller 地址或密钥需要可配置，沿用 `mihomo_config` 中的 `external-controller` 与 `secret`。

## 风险

- 前缀改变节点名称后，用户自定义配置中若引用旧节点名（如代理组）会失效。需在保存时检测并提示。
- 测速依赖核心运行；核心未运行、端口被占用或密钥不符时需要明确报错。
- controller 的 `delay` 接口在核心内部发起真实请求，会产生少量流量。

## 实施步骤

1. 数据库迁移：`name_prefix` 列，v2 → v3，旧数据默认为空。
2. 运行时：`ProfileSource` 携带前缀，`collect` 时改写 `name`；测试覆盖前缀与无前缀。
3. 订阅编辑：`SubscriptionSettingsPatch` 增加 `name_prefix`，编辑页增加输入框。
4. controller 客户端：读取 `external-controller` 与 `secret`，实现单节点 `delay` 调用与错误分类。
5. 页面与 App：点击 Tag 触发单节点测速，结果写入 `latency`，互斥执行。
6. 文档与测试门禁。

## 实施记录（2026-11-01）

- 数据库：`name_prefix` 列，`user_version` 2 → 3，旧数据为空串。保存时不 trim，保留用户输入的分隔空格（如 `HK `）。
- 运行时：`ProfileSource.name_prefix`，仅对订阅的 proxies 加前缀；用户自定义配置中的节点不加前缀。
- 节点：`NodeEntry.runtime_name` = 前缀 + 原名；延迟结果以运行时名称为键；卡片标题使用运行时名称（后续已移除 `display_name()`，见 nodes-from-core 计划）。
- 编辑页：增加"节点前缀"输入框。
- controller：`features/mihomo_controller`，读取 `external-controller` 与 `secret`，调用 `GET /proxies/{name}/delay`，错误分类（核心未运行、密钥、节点不存在、超时、不可达等）。
- 页面：延迟 Tag 可点击，测试中显示"测试中…"；与批量测试共用互斥。
- 测试门禁：`cargo fmt --check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 143 个通过。controller 测试包含本地 HTTP 服务器，验证请求路径、Bearer 头与响应解析。
- 未验证：界面点击、"测试中"状态与真实核心的测速结果，需要用户在运行中的应用里确认。
- 未完成：点击批量"测试延迟"按钮仍走 DNS 计时，尚未改为逐个调用 controller。这与"单节点测速"需求不冲突，但两种结果含义不同，需确认是否统一。

## 请求编码修正（2026-11-01）

- 路径段与查询值改用 WHATWG `encodeURIComponent` 规则（见 ADR 0015）。原实现的 `url` 路径编码器不编码 `&`、`=`、`+`。
- 测试以 Node 22 的 WHATWG `URL` 输出为参考。
- 名称为 `.` 或 `..` 的节点拒绝请求。
- 仅使用 WHATWG 编码，不使用 urlencode。mihomo 请求不调用 `reqwest` 的 `.query()`/`.form()`（它们用 form 编码）。套接字测试断言完整请求行。
- 说明：`core_manager/download.rs` 中访问 GitHub 发布接口的 `.query(&[("per_page", "100"), ("page", n)])` 仍使用 form 编码。它不是 mihomo 请求，参数只含数字，结果不变，因此本次未修改。
