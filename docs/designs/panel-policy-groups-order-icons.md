# 面板策略组：顺序、图标与性能优化设计

## 顺序与元数据

- 主窗口策略组树根的来源是 `policy_groups::store::load`，页面把 `id == builtin-fallback` 拆到 `fallback`，其余组把 `id == built-in-default-nodes` 移到第一位，最后追加 `fallback`。
- 面板在后台线程调用新的只读查询 `policy_groups::store::load_headers(path)`：`SELECT id, name, icon FROM policy_groups ORDER BY position, name`。它不执行 schema 初始化，不写数据库。
- 纯函数 `order_headers` 复现上面的顺序：拆分 fallback、默认组置顶、fallback 追加末尾，产出 `GroupMeta { name, icon }`。
- 元数据缓存按数据库文件的修改时间与长度（`FileStamp`）失效，缓存命中时不再打开 SQLite。数据库文件不存在、查询失败或没有策略组行时，回退到 runtime YAML 的 `proxy-groups`（只取 `type: select` 的组名与图标，保持旧行为），并写一条告警日志。
- `build_groups(proxies, meta)` 按元数据顺序匹配内核代理，只保留 `Selector`、非 `GLOBAL`、成员非空的组；这样出口分组即使运行时是 `select` 也不会进入列表，禁用或未生成的策略组自然被过滤。每个 `PanelGroup` 增加 `icon: Option<String>`。

## 状态与刷新

- `PanelGroupsState.groups` 改为 `Arc<Vec<PanelGroup>>`，其他字段保持不变；赋值时整表替换，选择时 `Arc::make_mut`（渲染持有的共享克隆通常已释放）。`PanelView::render` 克隆状态变成常数开销。
- 删除 `PanelGroupsState.order` 与每次读取 runtime 的 `read_order`；刷新线程只做：读取（带缓存）元数据 → `read_controller`（已有文件戳缓存）→ `fetch_proxies` → `build_groups`。
- `test_group` 的线程只执行 `healthcheck_provider` + `fetch_provider`，返回 `CoreProvider`；主线程在 `seq` 未过期时对现有组执行 `overlay_provider_delays`，避免再请求并解析全部 `/proxies`。
- 刷新成功后从组里收集图标地址调用 `group_icons::prefetch`；`open` 也先对已有组做一次预取，命中的磁盘缓存使首帧即可显示图标。
- 新增 `features::panel::PanelVisibility` 全局（由 `panel.rs` 在窗口句柄就绪/关闭/打开失败时设置），`features::panel::notify(cx)` 仅在面板可见时调用 `cx.refresh_windows()`；面板关闭后后台刷新、测速、图标下载完成都不再唤醒宿主窗口。

## 图标：宿主安全的缓存与下载

- 新模块 `features/panel/group_icons.rs`：
  - 全局 `PanelIconState`（`Global`）：`entries: HashMap<String, IconEntry>`（`File(PathBuf)` / `Pending` / `Failed(Instant)`），`drawn: HashMap<String, Arc<RenderImage>>` 与 `drawn_order: VecDeque<String>` 做最多 64 个 SVG 解码图缓存，`failed` 失败时间戳冷却 10 分钟。
  - 不读取 `IconSet`（主窗口打开时才加载），因此宿主可直接工作；`icon_name` 不使用，面板只显示图标本身。
  - `prefetch(cx: &mut App, urls)` 只在首次遇到地址时查询磁盘缓存 `icons::cached_picture`，结果记入 `entries`；缺失且未失败、未在途时投入下载队列。
  - 下载器使用惰性创建的全局队列与条件变量、最多 2 个固定工作线程；两个工作线程通过 `OnceLock` 共享同一个 `reqwest::blocking::Client`，调用 `web_image::download_with("icons", url, client)` 复用现有 30s 超时、4MB 限制与磁盘缓存。完成通过 oneshot 回主线程更新 `entries`，成功时若面板可见才通知重绘。
  - `icon(url, size, cx) -> AnyElement`：`File` 若是 SVG 则按 `url@size` 查缓存、未命中时同步读取并 `cx.svg_renderer()` 渲染（2x 尺寸）后按上限淘汰；PNG 直接 `img(path)`；`Pending` / `Failed` / 无图标返回同尺寸的淡色占位块。
- 本模块不依赖主窗口 `pages::components::icon_picker`，避免把主窗口全局状态带入宿主。

## 界面

- `group_list_view`：行左侧增加 18px 图标（`group_icons::icon`），再接原有名称 + 当前成员两行；右侧延迟与箭头不变。占位块与真实图标同尺寸，避免加载完成后行内容跳动。
- `group_detail_view`：顶部组名左侧显示 18px 图标；其余返回/测速、成员列表与当前成员高亮保持不变。
- `GROUPS_HEIGHT` 与 `panel_height` 公式不变（图标在行内，不改变高度）。
- 空态、错误态保持原文案；图标未就绪不显示错误，避免噪音。

## 测试策略

- `groups.rs`：`order_headers` 默认节点置顶、漏网之鱼最后；`build_groups` 只保留元数据命中的策略组（排除出口分组/空组/GLOBAL）、携带图标、顺序与元数据一致；选择与延迟覆盖测试保留并适配新结构；数据库不可用回退解析测试。
- `policy_groups::store`：只读头查询按 position/name 返回且读取图标。
- `group_icons.rs`：纯状态测试验证失败冷却、条目解析/占位不访问 `IconSet`（gpui 测试中渲染占位与缺失地址不 panic）。
- `panel.rs`：保留高度测试；可补一条列表/详情不改变高度的常量断言（不依赖截图）。
- 运行 `scripts/check.ps1` 并如实记录四项退出码与测试数。
