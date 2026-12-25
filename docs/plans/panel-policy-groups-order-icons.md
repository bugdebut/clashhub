# 面板策略组：顺序、图标与性能优化

## 目标

面板（`shell.panel`）里的策略组菜单需要：

1. 顺序与主窗口「策略组」页的树根一致：默认节点置顶，其余已启用的策略组按数据库 `position, name` 顺序，漏网之鱼最后；出口分组不作为策略组列在主面板里。
2. 每个策略组显示它在主窗口里配置的图标（列表和详情页头部），不依赖主窗口专属的 `IconSet` 全局状态。
3. 优化刷新、渲染与图标加载的性能和资源占用：常规刷新不再全量解析 `runtime.yaml`；渲染不再每帧深拷贝全部组和成员；测速不再重复拉取全部 `/proxies`；面板关闭后后台结果不触发重绘；图标下载有并发上限、磁盘缓存与内存缓存上限。

## 验收标准

- 面板策略组列表只包含当前内核里存在的、可选择的策略组，顺序严格符合主窗口规则，并携带数据库里的图标地址。
- 列表行与详情标题显示 18px 图标；图标缺失或下载失败显示占位块，不出现每帧重试或 panic；不加载 `IconSet`。
- 正常刷新读取 SQLite 的策略组头（`id, name, icon`，按 `position, name`）并带文件戳缓存；数据库不可用或为空时回退到 runtime 元数据，不阻塞面板。
- 测速只调用 healthcheck + `fetch_provider`，在主线程把结果覆盖回现有组，不再重新拉取全部代理。
- `PanelGroupsState.groups` 使用 `Arc<Vec<PanelGroup>>`，render 克隆为 O(1)；面板不可见时后台更新不调用全局重绘。
- 图标下载最多两个后台线程，共享同一个 HTTP client；SVG 解码图缓存有上限；失败地址冷却 10 分钟。
- 单元测试覆盖排序、图标归属、出口分组过滤、选择与延迟覆盖；`scripts/check.ps1` 四项均通过。
- 文档与 `CHANGELOG.md` Unreleased 同步更新。

## 影响范围

- 区域 ID：`shell.panel`。
- 代码：`src/features/panel/groups.rs`、新文件 `src/features/panel/group_icons.rs`、`src/features/panel/mod.rs`、`src/panel.rs`、`src/features/policy_groups/store.rs`、`src/features/policy_groups/mod.rs`、`src/features/subscription_manager/store.rs`。
- 文档：`docs/plans/panel-policy-groups-order-icons.md`、`docs/designs/panel-policy-groups-order-icons.md`、`docs/architecture.md`、`docs/features-detail.md`、`docs/ui-map.md`、`ui-regions.json`、`CHANGELOG.md`。

## 风险

- 主窗口修改策略组后数据库文件戳变化；缓存按数据库文件修改时间与大小失效，读取使用只读连接避免干扰主窗口写入。
- 数据库不可用、没有策略组行或旧版本时，回退到 runtime `proxy-groups` 元数据。
- 图标下载失败或并发请求：沿用失败冷却与在途去重；不记录每个失败以避免日志膨胀。
- 刷新与测速并发：继续使用 `seq` 丢弃过期结果；测速结果只覆盖延迟，不覆盖期间发生的新选择。
