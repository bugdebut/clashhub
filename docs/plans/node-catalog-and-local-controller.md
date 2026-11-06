# 节点入库、控制器走本地套接字、分组交互增强

日期：2026-11-01

## 目标

1. 所有节点信息存入本地 SQLite；订阅更新时更新已有节点的连接信息、删除已消失的节点；数据库中建立节点与订阅、分组的关联。
2. 订阅卡片显示包含的节点数量。
3. mihomo 的 RESTful 接口按平台改用 `external-controller-unix`（类 Unix）或 `external-controller-pipe`（Windows），不开启 HTTP 接口也能使用；这两项从 Mihomo 设置页移除，路径由程序写死在数据目录。
4. 节点分组可展开；右键菜单可编辑、删除、禁用；分组可拖动排序。

## 验收标准

### 节点入库

- SQLite 中有 `nodes` 表：节点 id、所属订阅、节点名、协议、服务器、端口、顺序、连接信息（节点的完整配置，JSON）。
- 更新订阅时：已有节点的连接信息被更新，新节点插入，订阅里已不存在的节点被删除。
- `node_group_members` 关联表记录节点与分组的关系；分组条件变化或节点变化后关系被重建。
- 节点列表、运行时配置的代理合集、分组匹配都以数据库为准，订阅 YAML 文件只作为下载缓存与 DNS 设置来源。
- 订阅卡片显示节点数量。

### 控制器

- 运行时配置写入 `external-controller-unix`（macOS/Linux）或 `external-controller-pipe`（Windows），路径固定在应用数据目录。
- Mihomo 设置页不再出现这两项。
- 客户端优先走套接字/命名管道；套接字不可用时回退到 TCP 地址。
- HTTP 请求在流上自行实现（请求行 + 头 + 响应解析）。

### 分组交互

- 分组卡片可展开，显示命中的节点。
- 右键菜单：编辑、删除、禁用/启用。
- 分组可拖动排序，顺序保存在数据库。

## 影响范围

- `src/features/subscription_manager/store.rs`：新增 `nodes`、`node_groups`、`node_group_members` 表与读写方法；分组从 `node-groups.yaml` 迁到数据库。
- `src/features/subscription_manager/nodes.rs`：节点模型与订阅同步。
- `src/features/node_groups/`：分组模型、求值、校验；持久化改为数据库。
- `src/features/runtime_config/`：代理合集从数据库取节点。
- `src/features/mihomo_controller/`：支持 Unix 套接字与 Windows 命名管道。
- `src/features/core_manager/`：套接字/管道路径。
- `src/config/default.yaml`：移除 `external-controller-unix`、`external-controller-pipe`。
- `src/pages/nodes.rs`、`src/pages/subscriptions/mod.rs`、`src/pages/node_groups.rs`：界面。

## 风险

- 数据库结构升级：现有 `subscriptions.sqlite3` 的 `user_version` 为 3，升级到 4 需要迁移，且不能丢用户的订阅数据。
- 节点 id 由"订阅 id + 节点名"组成，节点改名会被视为新节点（旧节点被删除），与订阅语义一致。
- 套接字路径需要在内核启动前清理旧文件，否则内核可能因路径已存在而启动失败。
- Windows 命名管道路径的命名规则与类 Unix 不同，需要分别实现。
- 拖动排序依赖 GPUI 的 `on_drag`/`on_drag_move`/`on_drop`，交互细节需要实际运行确认。

## 实施步骤

1. 数据库：节点与分组的表、迁移、读写方法。
2. 订阅更新时同步节点。
3. 运行时配置与节点页改用数据库节点。
4. 订阅卡片显示节点数量。
5. 控制器改走本地套接字/命名管道。
6. 分组界面：展开、右键菜单、禁用、拖动排序。
7. 测试与文档。

## 实施记录（2026-11-01）

- 数据库：`subscriptions.sqlite3` 升到版本 4，新增 `nodes`、`node_groups`、`node_group_members`；分组从 `node-groups.yaml` 迁入数据库，`features/node_groups/store.rs` 改为读写数据库。
- 节点同步：`SubscriptionStore::sync_nodes` 用 upsert 更新已有节点的连接信息、插入新节点、删除订阅里已不存在的节点；订阅新增与更新都会调用；删除订阅时它的节点一起删除。
- 数据库成为节点来源：节点列表、运行时配置的代理合集、分组匹配都读数据库；订阅 YAML 只留作 DNS 设置与下载缓存。启动时为没有节点的旧订阅补齐一次。
- 订阅卡片显示节点数量（数据库计数）。
- 控制器：运行时配置写入 `external-controller-unix`（数据目录下的 `mihomo.sock`）或 `external-controller-pipe`；两项从 Mihomo 设置页移除；客户端优先走套接字（自己拼 HTTP/1.1 请求并解析响应），失败时回退 TCP；启动内核前清理旧套接字文件。
- 分组界面：卡片可展开显示命中的节点；右键菜单有编辑、禁用/启用、删除；卡片可拖动排序，顺序存进数据库的 `position`。
- 实测：内核只监听本地套接字时（去掉 TCP `external-controller`），`curl --unix-socket` 与应用自己的客户端都能取到 `/providers/proxies`（两个合集、146 个节点）。
- 文档：ADR 0020、`docs/ui-map.md`、`docs/architecture.md`、README。
- 修复：`list_nodes` 只用一个占位符却绑定了每个订阅一个参数，多个订阅时查询失败，节点列表为空。改为按订阅数生成占位符；读取失败时在节点页显示原因而不是空白列表。
- 订阅卡片显示最后更新时间（`format_relative_time`：刚刚 / N 分钟前 / N 小时前 / N 天前）。
- 订阅更新的请求超时明确为 30 秒（`REQUEST_TIMEOUT`），连接超时 10 秒。
- 测试门禁：`cargo fmt --check` 通过；`cargo check --all-targets` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 190 个通过。
- 未验证：分组卡片的展开、右键菜单与拖动排序的实际交互，以及 Windows 命名管道的运行，需要在运行的应用里确认。
