# 设计：运行时配置 runtime.yaml 与订阅报错可关闭

对应计划：`docs/plans/runtime-config-merge.md`。

## 1. 模块边界与依赖方向

```
features/runtime_config  ──►  features/mihomo_config   (读取自定义配置的运行时视图)
        │                 ──►  features/subscription_manager (读取启用订阅列表与正文)
        │                 ──►  features/config_support      (deep_merge、atomic_write)
        │                 ──►  features/core_manager        (app_data_dir)
        ▼
  应用数据目录/runtime.yaml

pages/subscriptions  ──►  app (清空报错)        // 不直接读写 runtime_config
```

- `runtime_config` 是新功能模块，只依赖下层模块，不被 `mihomo_config` 或 `subscription_manager` 反向依赖。
- 页面不直接访问 `runtime.yaml` 或订阅文件路径。
- `subscription_manager` 只新增一个只读接口，不暴露 `files_dir`。

## 2. 公共接口

### `subscription_manager::store::SubscriptionStore`（新增）

```rust
pub fn read_profile(&self, subscription: &Subscription) -> Result<String, String>
```

- 读取 `files_dir/<file_name>` 的正文。
- 失败返回带上下文的错误（包含订阅 `name`，不包含正文）。

### `features::runtime_config`（新模块）

```rust
pub struct ProfileSource { pub name: String, pub yaml: String }

pub struct RuntimeConfig { pub value: Value, pub warnings: Vec<String> }

// 纯函数：合并自定义配置与订阅正文，不做 IO。
pub fn build_runtime(custom: &Value, profiles: &[ProfileSource]) -> Result<RuntimeConfig, String>

// 写入 runtime.yaml（atomic_write，Unix 0600）。
pub fn write_runtime(path: &Path, runtime: &Value) -> Result<(), String>

// 入口：读取启用订阅 -> 合并 -> 写入，返回合并后的报错文本（None 表示无问题）。
pub fn regenerate(custom: &Value, store: &SubscriptionStore, path: &Path) -> Option<String>
```

- `build_runtime` 与 `write_runtime` 便于单元测试。
- `regenerate` 是调用方使用的入口，`mihomo_config` 与 `app.rs` 都通过它生成运行时配置。
- 警告（如订阅解析失败）与写入错误合并成一条文本，由调用方展示。

## 3. 合并规则

输入：自定义配置 `custom`，以及按订阅顺序排列的 `profiles`。

输出 `runtime`：

1. **proxies**：`custom.proxies`（若有）后接每个启用订阅的 `proxies`，按订阅顺序直接拼接，不去重。非数组字段跳过并记录警告。
2. **dns.proxy-server-nameserver**：`custom.dns.proxy-server-nameserver` 与每个订阅的 `dns.proxy-server-nameserver` 合并。保持顺序，去除完全相同的字符串，避免重复解析。
3. **dns.proxy-server-nameserver-policy**：
   - 若 `custom` 或任一订阅中存在该字段，按"自定义优先、订阅补充"合并键值；同键时自定义覆盖订阅。
   - 若合并后没有该字段，且 `dns.proxy-server-nameserver` 非空，则按第 4 节规则生成。
4. **其余字段**：来自 `custom`，不做订阅合并（订阅里的 `dns` 其他键不参与）。

## 4. 自动生成 proxy-server-nameserver-policy

仅在 `dns.proxy-server-nameserver` 非空且 policy 为空时执行。

对每个节点 `proxies[i]`：

- 读取 `server` 字段。缺失或非字符串：跳过。
- 若能解析为 IP 字面量（`IpAddr`，含 IPv6）：跳过，不需要解析。
- 否则视为域名，生成映射：`<server> → proxy-server-nameserver 列表`。
- 同一域名只生成一次（重复 `server` 去重）。
- 生成值为 `dns.proxy-server-nameserver` 的完整列表（字符串数组）。

输出示例：

```yaml
dns:
  proxy-server-nameserver:
    - https://doh.pub/dns-query
  proxy-server-nameserver-policy:
    node.example.com:
      - https://doh.pub/dns-query
```

说明：文档示例中的值为字符串；本设计使用数组，因为文档同时允许字符串或数组（`nameserver-policy` 的值支持字符串/数组）。

## 5. 错误与降级路径

| 情况 | 行为 |
|---|---|
| 启用订阅正文读取失败 | 跳过该订阅，`build_runtime` 返回的警告列表包含其名称，其余订阅继续合并 |
| 订阅 YAML 解析失败 | 同上，跳过并记录警告 |
| 订阅 `proxies` 不是数组 | 跳过该订阅的 proxies，保留其他字段 |
| 节点缺少 `server` 或非字符串 | 跳过该节点的 policy 生成，节点本身保留 |
| `custom` 结构异常 | 返回 `Err`，不写入 `runtime.yaml`，并通过 `persistence_error` 风格的状态展示 |
| `write_runtime` 失败 | 返回 `Err`，由调用方显示在订阅页报错区域 |

- 警告不会静默丢弃：`build_runtime` 返回 `(Value, Vec<String>)`，警告通过订阅页报错区域展示。
- 不记录订阅正文、密码、UUID 等敏感字段。

## 6. 何时生成 runtime.yaml

- 自定义 Mihomo 配置保存成功后（`schedule_save`），由 `mihomo_config` 调用 `runtime_config::regenerate`。
- 恢复默认（`reset`）且保存成功后，同样重新生成。
- 订阅新增、启用/禁用、编辑、删除、更新成功后，由 `app.rs` 的 `regenerate_runtime` 调用同一入口。
- 启动时不主动生成：应用启动不会自动写入 `runtime.yaml`，首次生成发生在上述任一操作之后。这与原设计"启动后生成一次"不同，原因是启动路径未接入，且启动时不需要改写用户文件。

错误处理：运行时生成失败时，`mihomo_config` 把错误追加到已有的保存错误之后，不覆盖保存错误；`app.rs` 写入订阅页的 `action_error`。

本次不引入后台线程：生成是同步的小文件操作，与现有订阅保存的同步写入保持一致。

## 7. 订阅页报错可关闭

- `add_error` 与 `action_error` 各自的 `Alert` 增加关闭按钮。
- 点击后将对应状态设为 `None`，并刷新窗口。
- 不改变报错的产生逻辑，只新增清除入口。
- 报错 ID 保持不变（`subscription-add-error`、`subscription-action-error`）。

## 8. 测试策略

- `runtime_config`（纯函数，单元测试）：
  - 拼接多个订阅的 proxies，顺序保持，不去重。
  - `proxy-server-nameserver` 合并去重。
  - 自定义 policy 存在时保留，不覆盖。
  - 无 policy、有 nameserver、节点为域名：生成映射。
  - 节点为 IPv4、IPv6 字面量：不生成。
  - `proxy-server-nameserver` 为空：不生成。
  - 同一域名多个节点：只生成一条。
  - 订阅 proxies 非数组、节点缺 server：跳过并给出警告。
  - 输出可被 serde_yaml 重新解析。
- `store.read_profile`：写入后可读回；文件缺失返回错误。
- 页面：关闭按钮逻辑通过 `app` 层方法测试（清空状态）；视觉行为需运行应用目视确认。

## 9. 配置与平台

- 文件路径：`app_data_dir()/runtime.yaml`，与 `settings.yaml` 同级。
- 权限：与 `settings.yaml` 一致，Unix 下使用 0600（`atomic_write` 已有该处理）。
- 平台差异：仅路径分隔符，无平台分支。

## 10. 与现有模块的兼容性

- `MihomoSettings::runtime_yaml` 目前标记 `dead_code`，本次会被使用，移除该标记。
- 不改变 `settings.yaml` 或订阅 SQLite 的格式。
- 旧版本没有 `runtime.yaml`，首次生成即创建。
