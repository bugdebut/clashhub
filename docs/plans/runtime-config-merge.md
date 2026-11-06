# 计划：运行时配置 runtime.yaml 与订阅报错可关闭

## 目标

1. 订阅页的报错提示可以手动关闭。
2. 生成运行时配置 `runtime.yaml`：合并自定义 mihomo 配置与所有启用订阅中的 `proxies`、`dns.proxy-server-nameserver`、`dns.proxy-server-nameserver-policy`。
3. 若合并结果没有 `dns.proxy-server-nameserver-policy`，根据 `dns.proxy-server-nameserver` 与 `proxies` 中的节点 `server` 自动生成。

## 已确认的需求（来自用户）

- 多个启用订阅的 `proxies`：直接拼接，不去重。
- `dns.proxy-server-nameserver`：订阅与自定义合并，两边都生效。
- 自动生成的 policy：节点域名映射到 `proxy-server-nameserver` 列表。
- `runtime.yaml` 位置：应用数据目录根，与 `settings.yaml` 同级。
- 订阅页报错：`add_error` 与 `action_error` 两条都加关闭按钮。

## 参考规则（mihomo 文档 https://wiki.metacubex.one/config/dns/）

- `proxy-server-nameserver`：代理节点域名解析服务器，仅用于解析节点域名。
- `proxy-server-nameserver-policy`：格式同 `nameserver-policy`，键支持域名通配，仅当 `proxy-server-nameserver` 非空时生效。
- 配置示例：`proxy-server-nameserver-policy: 'www.yournode.com': '114.114.114.114'`。

## 验收标准

1. 订阅页两条报错都显示关闭按钮，点击后该报错消失，其他状态不受影响。
2. `runtime.yaml` 在启动和配置变化后生成，内容包含合并后的 `proxies` 与 `dns` 三个字段。
3. 有自定义 `proxy-server-nameserver-policy` 时，保留原值，不覆盖。
4. 没有 policy 且 `proxy-server-nameserver` 非空时，为每个域名型节点 `server` 生成映射；IP 型 `server` 跳过。
5. `proxy-server-nameserver` 为空时，不生成 policy（与文档"仅当 proxy-server-nameserver 非空时生效"一致）。
6. 生成的 `runtime.yaml` 可被 serde_yaml 重新解析。
7. 门禁通过：fmt、check、clippy（-D warnings）、test。

## 范围

- 新增 `src/features/runtime_config/mod.rs`：合并与 policy 生成的纯函数，以及写入 `runtime.yaml` 的函数。
- 修改 `src/features/mod.rs`：注册新模块。
- 修改 `src/pages/subscriptions/mod.rs`：两条 `Alert` 增加关闭按钮。
- 修改 `src/app.rs`（或订阅状态处）：新增清空报错的方法。
- 文档：`docs/designs/runtime-config-merge.md`、`docs/architecture.md`、`docs/ui-map.md`（如页面行为变化）。

## 非目标

- 不启动 mihomo 内核（`core_manager` 当前没有启动逻辑，本次只生成文件）。
- 不改变订阅下载与存储逻辑。
- 不对 `proxies` 去重。
- 不实现 `runtime.yaml` 的 UI 展示。

## 风险

- **同名节点冲突**：直接拼接可能产生重复 `name`，mihomo 会报错。这是用户确认的行为，需在文档中说明。
- **域名型 server 判断**：需区分 IP 与域名。IPv6 字面量需正确识别。
- **订阅 YAML 结构不规范**：`proxies` 不是数组、或节点缺少 `server`，应跳过并记录，而不是让整体失败。
- **自定义 policy 与自动生成冲突**：规则是"有则保留"，不会自动合并追加。

## 回退

删除 `src/features/runtime_config/`、撤回 `features/mod.rs` 注册与订阅页改动。`runtime.yaml` 为派生文件，删除不影响用户的 `settings.yaml`、`application.yaml` 或订阅数据。

## 状态

- [x] 规划
- [x] 设计（见 `docs/designs/runtime-config-merge.md`）
- [x] 编码
- [x] 测试
- [x] 文档

## 验收结果

- 订阅页两条报错均可手动关闭：已在运行应用中验证（用户确认）。
- 添加订阅后生成 `runtime.yaml`，包含 103 个节点、`dns` 与 `proxies`：已验证。
- 设置 `dns.proxy-server-nameserver` 后，保存触发重新生成，并生成 `proxy-server-nameserver-policy`，键为唯一的域名型节点 `gheianygh.owolist.cn`：已验证。
- 门禁：`cargo fmt --check`、`cargo check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test`（48 passed）均退出码 0。

## 实际交付与偏差

- 接线位置：设计原定由 `app` 层统一触发，实现时发现 `mihomo_config` 的保存路径不能依赖 `app`（会形成反向依赖），因此 `mihomo_config` 直接调用 `runtime_config::regenerate`。`app.rs` 的订阅变更路径也调用同一入口。
- 新增入口 `runtime_config::regenerate(custom, store, path)`，统一完成读取启用订阅、合并、写入与报错收集；`build_runtime` 与 `write_runtime` 保留为纯函数与写入函数。
- `reset` 恢复默认后也会重新生成运行时配置（仅在保存成功时）。
- 运行时生成失败时，错误追加到 Mihomo 页面的已有保存错误之后，不覆盖保存错误。
- 修正 `ui-regions.json` 中 `page.subscriptions` 的 `source` 路径。

## 已知限制与后续

- `runtime.yaml` 目前只是生成的文件，尚未被 mihomo 内核读取：`core_manager` 没有启动内核的逻辑，属于后续范围。
- 多个启用订阅的 `proxies` 直接拼接不去重，同名节点会导致 mihomo 启动报错。这是用户确认的规则，建议后续在界面给出提示。
- 运行时生成的错误展示位置不统一：订阅变更显示在订阅页，Mihomo 设置保存显示在 Mihomo 页。
- 未覆盖的自动化测试：`regenerate` 依赖真实的应用数据目录，目前只通过运行应用验证；`reset` 与 `schedule_save` 的接线只做了编译和运行时验证，没有单元测试。
