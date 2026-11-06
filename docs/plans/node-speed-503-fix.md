# 节点测速 503 修复

日期：2026-11-01

## 目标

节点页单节点测速一直失败，界面提示 `controller 返回 HTTP 503`。需要定位根因并修复，让测速能返回真实延迟；同时把 503 这类"内核测速失败"翻译成可读原因，而不是裸露状态码。

## 验收标准

- 默认配置不再把出口网卡写死为 `en0`，改为留空（内核自动选择）。在出口网卡不是 `en0` 的机器上，所有节点测速返回真实延迟而不是 503。
- `GET /proxies/{name}/delay` 返回 503 时，界面给出"内核无法通过该节点访问测试 URL"的原因，并提示检查测速 URL 与内核配置中的 `interface-name`，不再显示裸的 `HTTP 503`。
- 测速超时上限改为 mihomo 能接受的值（内核把 `timeout` 当 int16 解析，超过 32767 会返回 400）。
- 已保存的非法超时值在读取时被夹紧，不会再让测速请求返回 400。
- `interface-name` 在 mihomo 配置页有说明文字，指明写错网卡会导致所有节点连接失败。

## 影响范围

- 配置：`src/config/default.yaml`（`interface-name`、`speed-test-timeout` 注释）。
- 测速：`src/features/mihomo_controller/mod.rs`（503 / 400 的错误映射、核心错误信息提取）。
- 程序配置：`src/features/application_config/mod.rs`（超时范围与读取夹紧）。
- mihomo 配置：`src/features/mihomo_config/mod.rs`（`interface-name` 字段说明）。
- 文档：ADR 0017、`docs/ui-map.md`、README。

## 风险

- 改动 `interface-name` 会影响所有出站连接。留空时内核按系统路由表选择出口，与 mihomo 官方默认一致；`tun.auto-detect-interface` 仍为 `true`。
- 用户的 `settings.yaml` 若显式写了 `interface-name`，仍按用户设置生效，不在此改动范围内。
- 超时上限从 60000 降到 32767 是行为收窄，属于内核接口限制（int16），必要。

## 实施步骤

1. 复现并定位 503 的根因（在内核上直接调用 delay 接口对照配置）。
2. 默认配置 `interface-name` 置空。
3. `mihomo_controller` 区分 503（测速失败）与 400（参数被拒），提取内核返回的 message。
4. `application_config` 收紧超时范围并在读取时夹紧。
5. `mihomo_config` 为 `interface-name` 增加说明。
6. 测试与文档。

## 实施记录（2026-11-01）

- 根因：`src/config/default.yaml` 默认 `interface-name: en0`；本机 `en0` 无 IP 地址，内核所有出站拨号失败，`GET /proxies/{name}/delay` 因此返回 503（`DIRECT` 同样失败）。改为 `interface-name: ""`。
- 复现与验证：用本机 `runtime.yaml` 启动内核直接调用 delay 接口，`interface-name: en0` 时 503，删除该键后 200（`DIRECT` 42 ms、节点 195 ms）。
- 附带修复：内核按 int16 解析 `timeout`，实测 `timeout=60000` 返回 400 `{"message":"Body invalid"}`。超时上限改为 32767，读取时用 `clamp_speed_test_timeout` 夹紧。
- `features/mihomo_controller`：`DelayError::TestFailed(String)`（503）与 `DelayError::BadRequest(String)`（400）；`core_message` 提取内核 `{"message": ...}`，过滤内核的通用文案。
- `features/application_config`：`SPEED_TEST_TIMEOUT_RANGE` 收窄为 `1000..=32767`，新增 `DEFAULT_SPEED_TEST_TIMEOUT` 与 `clamp_speed_test_timeout`。
- `features/mihomo_config`：`interface-name` 字段增加说明文字（写错网卡会导致 503）。
- 文档：ADR 0017、`docs/designs/node-speed-503-fix.md`、`docs/ui-map.md`、`docs/architecture.md`、README。
- 测试门禁：`cargo fmt --check` 通过；`cargo check --all-targets` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 169 个通过（新增 8 个）。
- 未验证：应用内点击延迟 Tag 的交互与界面文案，需要用户在运行中的应用里确认；旧的 `runtime.yaml` 会在下次启动内核时重新生成（不再含 `interface-name`）。
