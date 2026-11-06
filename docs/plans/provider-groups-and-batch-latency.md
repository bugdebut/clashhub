# 代理合集（proxy-providers）与按合集批量测速

日期：2026-11-01

## 目标

1. 节点延迟 Tag 改用 soft 风格（浅色底 + 同色文字），提高可读性。
2. 运行时配置按订阅来源把节点归集为 `proxy-providers`，一个订阅一个合集，合集名即订阅名。
3. 全局"测试延迟"按钮按代理合集批量测试：选择"全部"时对每个合集调用 `GET /providers/proxies/{name}/healthcheck`；选择单个订阅时只测该合集。
4. 批量测试结束后更新所有节点的延迟结果。

## 验收标准

- 运行时配置中订阅节点不再出现在顶层 `proxies`，而是出现在 `proxy-providers.<订阅名>.payload`（`type: inline`），节点名前缀照旧生效。
- 每个代理合集带 `health-check`（`enable: false`，`url` 与 `timeout` 取自程序配置的测速设置），因此只有手动触发时才测速，不产生后台流量。
- 节点列表来自内核的 `GET /providers/proxies`，按订阅名匹配到对应的合集；合集缺失时报出"需要重启内核"。
- 全局"测试延迟"按钮：对当前选择的合集调用 `GET /providers/proxies/{name}/healthcheck`，随后读取合集里各节点的延迟并更新 Tag。
- 测速成功的节点显示延迟（绿/橙/红），失败的节点显示红色 `error`，悬停显示原因。
- 单节点测速（点击延迟 Tag）行为不变。

## 影响范围

- `src/features/node_latency`：只保留延迟结果类型，删除已被内核测速取代的 DNS 计时实现。
- `src/features/runtime_config`：生成 `proxy-providers`。
- `src/features/mihomo_controller`：新增代理合集接口（列表、healthcheck）。
- `src/features/subscription_manager/nodes.rs`：节点列表按合集匹配。
- `src/app.rs`：节点列表刷新、批量测速、运行时配置生成参数。
- `src/pages/nodes.rs`：soft 风格 Tag、批量测速按钮。
- `src/features/mihomo_config`：生成运行时配置时传入测速设置。
- 文档：ADR 0018、`docs/ui-map.md`、`docs/architecture.md`、README。

- 内核不会把代理合集里的节点放进 `/proxies`，只有被 `proxy-groups` 引用时才会出现。因此节点列表必须改用 `/providers/proxies`。
- 合集名即订阅名：改名后要重启内核才生效，与节点前缀的行为一致（节点页会提示"未在内核中找到"）。
- `healthcheck` 是同步接口，内核 10 并发地测合集里的节点；节点多时一次批量测速可能需要几十秒。界面显示"测试中…"，请求超时要按节点数推算。
- 内核的 `health-check.enable` 为 `true` 时会按 `interval`（默认 300 秒）后台测速并消耗流量，因此这里固定 `enable: false`，只保留手动触发。

## 实施步骤

1. 用真实内核验证 `type: inline` 的代理合集与 `healthcheck` 接口。
2. `node_latency` 收缩为结果类型。
3. `runtime_config` 生成 `proxy-providers`。
4. `mihomo_controller` 增加合集接口。
5. `nodes.rs` 与 `app.rs` 改用合集。
6. 页面：soft Tag、批量测速。
7. 测试与文档。

## 实施记录（2026-11-01）

- 运行时配置：`runtime_config::build_runtime` 生成 `proxy-providers.<订阅名>`（`type: inline`、`payload` 为带前缀的节点、`health-check` 为 `enable: false` + 测速 URL/超时）；顶层 `proxies` 只保留用户自己写的节点；订阅节点不再进顶层列表。同名订阅只保留第一个并给出警告；没有节点的订阅不生成合集。
- 内核接口：`mihomo_controller` 增加 `fetch_providers`（`GET /providers/proxies`）、`healthcheck_provider`（`GET /providers/proxies/{名}/healthcheck`）与 `DelayError::ProviderNotFound`；删除不再使用的 `fetch_proxies`。
- 节点列表：`nodes.rs` 改为按合集匹配（`match_core_nodes`），新增 `missing_providers`；`NodeEntry` 去掉只被 DNS 计时使用的 `server`/`port`。
- 批量测速：`app.rs` 的 `measure_node_latency`（DNS 计时）替换为 `measure_providers_latency`：对当前选择的合集逐个调用 healthcheck，再读回结果合并进延迟表；请求超时按 `节点数 / 10 × 超时 + 30 秒` 推算。
- `node_latency` 模块收缩为延迟结果类型（`Latency`、`Band`、`band()`），DNS 解析计时实现删除。
- 页面：延迟 Tag 改为 soft 风格（`Tag::custom`，状态色 16% 底、同色文字、36% 边框）；"测试延迟"按钮改为按合集批量测速。
- 测速设置保存后会重新生成运行时配置，使合集的 `health-check` 跟随新的 URL 与超时。
- 实测：用真实订阅生成运行时配置并启动内核，两个合集（白月光 104 个节点、网际快车 42 个节点）注册成功；`healthcheck` 返回 204，104 个节点一次批量测速约 18 秒，95 个节点有延迟、9 个失败。
- 测试门禁：`cargo fmt --check` 通过；`cargo check --all-targets` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 155 个通过。
- 未验证：节点页的 soft Tag 外观与按钮交互，需要用户在运行中的应用里确认。
