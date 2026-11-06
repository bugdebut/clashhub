# 测速参数设置（测试 URL 与超时）

日期：2026-11-01

## 目标

节点页可快捷设置单节点测速的测试 URL 与超时（ms），写入程序配置。默认值：URL `https://www.gstatic.com/generate_204`，超时 `5000` ms。

接口与 curl 对照：

```text
curl --location --request GET 'http://{external_controller}/proxies/{节点名}/delay?url={测试url}&timeout={超时ms}' --header 'Authorization: Bearer {secret}'
```

## 验收标准

- 程序配置 `application` 下新增 `speed-test-url` 与 `speed-test-timeout`，默认值如上。
- 节点页提供输入 URL 与超时的控件，修改后立即保存到程序配置，重启后保留。
- 单节点测速使用设置中的 URL 与超时，而不是常量。请求路径与 query 按 WHATWG 编码（ADR 0015）。
- 超时输入被限制在合理范围（1000–60000 ms）。非法输入回退到上一个有效值，并提示。
- URL 为空或不是 `http`/`https` 时拒绝保存，并提示。
- 批量测试与单节点测试使用同一组设置。
- 结果说明中的测试 URL 反映实际使用的值。

## 影响范围

- 配置：`src/config/default.yaml` 的 `application` 段，`features/application_config`（getter、setter、规范化）。
- 测速：`features/mihomo_controller`（URL 与超时改为参数）；`app.rs`（读取设置传入后台线程）。
- 页面：`pages/nodes.rs` 增加设置控件。
- 文档：`docs/ui-map.md`、ADR 0016。

## 风险

- 超时必须大于 0，否则所有测试都失败。规范化在写入时完成，读取时不再检查。
- 请求的 HTTP 超时（reqwest）应略大于 mihomo 的超时，否则客户端先断开。当前为 mihomo 超时 + 2 秒。
- 测试 URL 会经节点访问，若设置为大文件地址会消耗流量。界面只提示，不限制。

## 实施步骤

1. 默认配置与 `ApplicationSettings` 的 getter/setter，含规范化与测试。
2. `mihomo_controller`：`test_node_delay` 接收 URL 与超时参数，请求超时由超时参数推导。
3. `app.rs`：`measure_node_speed` 从设置读取并传入。
4. 节点页：URL 输入与超时输入，保存时校验。
5. 测试与文档。

## 实施记录（2026-11-01）

- 程序配置：`application.speed-test-url`、`application.speed-test-timeout`，默认值如上。
- `ApplicationSettings`：`speed_test_url`、`speed_test_timeout`、`set_speed_test_url`、`set_speed_test_timeout`；规范化函数 `normalize_speed_test_url`、`normalize_speed_test_timeout`。
- `mihomo_controller`：`test_node_delay` 与 `delay_url` 接收 URL 与超时；HTTP 超时 = 测试超时 + 2 秒。`/proxies` 列表使用固定超时。
- `app.rs`：`measure_node_speed` 读取设置传入后台线程；`save_speed_test_settings` 先校验再保存。
- 节点页：测速行（URL 输入、超时输入、保存），错误显示在页头。
- 测试门禁：`cargo fmt --check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 162 个通过。新增测试覆盖默认值来自默认配置、URL 与超时的校验、以及配置的 URL 与超时在套接字上的完整请求行。
- 未验证：节点页的输入与保存交互，以及真实内核下的测速结果，需要用户在运行中的应用里确认。
