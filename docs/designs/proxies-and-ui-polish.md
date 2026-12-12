# 设计：内核代理信息与界面打磨

## 共享模型（先定死，各处照着写）

### `GET /proxies` 的完整读法

放在 `src/features/mihomo_controller/mod.rs` ✓（那里已经有 `parse_providers` 与 `parse_selections` ✓）：

```rust
/// One proxy of the core, as `GET /proxies` describes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreProxy {
    pub name: String,              // The name the core knows it by.
    pub kind: String,              // Protocol type, e.g. `Vless` or `Selector`.
    pub now: Option<String>,       // The member a group points at.
    pub fixed: Option<String>,     // The member that is pinned (URLTest/Fallback).
    pub empty_fallback: Option<String>, // The member to fall back to.
    pub all: Vec<String>,          // The members of a group.
    pub delay: Option<u64>,        // The last measured delay, in ms.
    pub alive: bool,
    pub udp: bool,
    pub uot: bool,
    pub xudp: bool,
    pub tfo: bool,
    pub mptcp: bool,
    pub smux: bool,
    pub provider: Option<String>,  // The provider the node belongs to.
}

pub fn parse_proxies(body: &str) -> Result<Vec<CoreProxy>, DelayError>;
pub fn fetch_proxies(controller: &Controller) -> Result<Vec<CoreProxy>, DelayError>;
```

- `delay` 取 `history` 最后一条的 `delay` ✓（与 `ProviderProxy.delay` 同一个取法 ✓）。
- `parse_selections` 的签名**不变** ✓，内部改用 `parse_proxies` ✓（只留有 `now` 的 ✓）。
- 字段一个一个都要有 `#[serde(default)]` ✓：内核不一定都给 ✓。

### 能力字段

放在 `src/features/subscription_manager/nodes.rs` ✓：

```rust
pub struct NodeCaps {
    pub udp: bool, pub uot: bool, pub xudp: bool,
    pub tfo: bool, pub mptcp: bool, pub smux: bool, pub alive: bool,
}

pub fn caps_by_runtime_name(proxies: &[CoreProxy]) -> HashMap<String, NodeCaps>;
```

（旧的 `caps_by_runtime_name(&[CoreProvider])` 换成上面这个 ✓ —— 能力现在从 `/proxies` 来 ✓。）

### 策略组的当前成员

放在 `src/features/policy_groups/mod.rs` ✓：

```rust
/// What the core says about one group.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupSelection {
    pub now: Option<String>,
    pub fixed: Option<String>,
    pub empty_fallback: Option<String>,
    pub delay: Option<u64>,
}
```

`PolicyGroupsState.selections` 从 `HashMap<String, String>` 改成 `HashMap<String, GroupSelection>` ✓。
读它的地方改 `.get(&name).and_then(|s| s.now.clone())` ✓。

### 表格单元格

放在 `src/pages/components/data_table.rs` ✓：

```rust
/// A cell whose content stands in the middle of the row.
pub fn cell(id: impl Into<ElementId>, content: impl IntoElement) -> AnyElement;

/// The same, with text.
pub fn cell_text(id: impl Into<ElementId>, text: impl Into<SharedString>, style: Option<TextStyleRefinement>) -> AnyElement;
```

- `cell_text` 内部包一层 `div().h_full().flex().items_center()` ✓ → 用它的单元格自动居中 ✓。
- 自绘内容的单元格用 `cell(id, content)` ✓。
- 控件的单元格（crate 自己画的 ✓）不管 ✓。

### 测速中的样子

`src/pages/components/node_card.rs` 里已有 `delay_text(latency, theme) -> (String, Hsla)` ✓ →
测速中的时候**不查延迟**，直接给「测速中...」与灰色 ✓（`theme.muted_foreground` ✓）。

## 各条怎么做

### 1. 节点与分组的最新延迟与能力

- 内核的 `/proxies` 在**读节点列表**时一起读 ✓（`app.rs` 的 `refresh_nodes` 那一路 ✓），
  把每个节点的 `delay` 写进 `app.subscriptions.latency` ✓（`Latency::Measured` ✓，`via` 用 provider 名 ✓），
  把能力写进 `app.subscriptions.node_caps` ✓。
- 节点页多出能力列 ✓：udp ✓、uot ✓、xudp ✓、tfo ✓、mptcp ✓、smux ✓、存活 ✓。
- 数据库里的上次结果**留着** ✓：内核没有测过时用它 ✓（内核没跑时也是它 ✓）。

### 2. 单元格垂直居中

见上面的 `cell` / `cell_text` ✓。八个 `render_td` 都要过一遍 ✓：
`pages/nodes/table.rs` ✓、`pages/connections.rs` ✓、`pages/logs.rs` ✓、
`pages/policy_groups/{view,tree_table,rules}.rs` ✓、`pages/tests/{unlock_check,exit_check}.rs` ✓。

### 3. 测速字段是纯文字

- 延迟格不再用按钮 ✓，改成文字 ✓；测速中的节点显示灰色的「测速中...」✓。
- 测速的入口留在右键菜单 ✓（节点页与成员表本来就有 ✓）。

### 4. 树显示 now 或 fixed + 树与表格的测速

- `TreeNode` 加一个字段 `current: Option<String>` ✓（组的当前成员 ✓）。
- 策略组的树：`now` 优先 ✓，没有 `now` 就显示 `fixed` ✓（固定的成员 ✓），标上「固定」✓。
- 出口组的树：同样 ✓。
- 树的右键菜单加「测试延迟」✓：
  - 出口分组行 → `app.measure_group_latency(id, cx)` ✓（现成的 ✓）；
  - 策略组行 → 测它当前指向的成员 ✓：成员是出口分组就 `measure_group_latency` ✓，
    是节点就 `measure_node_speed` ✓（provider 用这个节点所属的订阅 ✓ —— 传空串是不行的 ✓，`measure_node_speed` 一律走 provider 那条路 ✓）。
- 成员表里的组行也给出这个测速入口 ✓（今天是只画文字、不能点 ✓ → 改成能测 ✓）。

### 5. 策略视图

- **不再每帧重算**：`flow_chart::Plot::prepaint` 每帧都把 `self.layout` 清掉重算 ✓ →
  只在**图变了**的时候重算 ✓（用图的一个指纹判断 ✓：节点、连接、计数 ✓）。
- **完整的入口—出口链路**：出口层现在把单个节点合并成「单个节点 ×N」✓ → 不合并了 ✓，
  出口分组下面再画一层**它当前指向的节点** ✓，链路于是是
  规则 → 策略组 → 出口分组 → 节点 ✓。
- **链接去向不显示**：链接上不再写「出口」「N 个节点」✓（只留 tooltip ✓）。

### 6. 已关闭连接

- `ConnectionsState` 多一个 `closed: Vec<Connection>` ✓。
- 每次拿到新的快照 ✓，跟上一份比 ✓：**不见了**的连接就是关了的 ✓ → 记进 `closed` ✓（留最近 500 条 ✓）。
- 页面加标签页 ✓：「活动连接」「已关闭连接」✓；两张表共用一个 delegate ✓，只是喂不同的数据 ✓。
- 标签页选中项放在 `App` 的页面状态里 ✓（跟 `app.logs.tab` 一样 ✓）。

### 7. 内核服务

- **重启服务**按钮 ✓：给服务发 `restart` ✓（服务端已经有了 ✓）→ 发完刷新状态 ✓。
- **退出程序时也退出服务**开关 ✓：
  - 新的设置键 `stop-core-on-quit` ✓（`application.yaml` 的 `application:` 段 ✓）✓；
  - 默认**关** ✓（老行为不变 ✓）；
  - 退出时 ✓（`tray.rs` 的退出项 ✓）：开关开着就把内核停掉 ✓ ——
    服务跑着的内核让服务自己停 ✓（发 `stop` ✓），程序自己起的内核直接停 ✓。
  - 服务本身不停 ✓（Windows 上结束计划任务要管理员 ✓，退出时弹密码不行 ✓）。

### 8. 状态栏

- 三个数字块给**固定宽度** ✓，文字在块里靠右 ✓ → 长度变了也不跳 ✓。
- 评分的颜色用 `cleanip_report::score_color` ✓；上传用 `core_charts::upload_color` ✓、
  下载用 `core_charts::download_color` ✓ → 上传下载分成两段，各自一个颜色 ✓。

## 文件归属（并行改，不许越界）

| 谁 | 独占的文件 |
|---|---|
| A 基础模型 | `src/features/mihomo_controller/mod.rs`、`src/features/subscription_manager/nodes.rs`、`src/features/policy_groups/mod.rs`、`src/app.rs`（第一轮） |
| B 节点页 | `src/pages/nodes/table.rs`、`src/pages/nodes/mod.rs` |
| C 表格壳与其余页 | `src/pages/components/data_table.rs`、`src/pages/logs.rs`、`src/pages/tests/unlock_check.rs`、`src/pages/tests/exit_check.rs`、`src/pages/policy_groups/rules.rs` |
| D 状态栏 | `src/ui/status_bar.rs`、`src/pages/components/core_charts.rs` |
| E 策略组页 | `src/pages/policy_groups/{tree_table,groups,exits}.rs` |
| F 策略视图 | `src/pages/policy_groups/{view,flow_chart}.rs` |
| G 连接页 | `src/features/core_stats/{mod,connections}.rs`、`src/pages/connections.rs`、`src/app.rs`（第二轮） |
| H 服务与退出 | `src/pages/settings/{core,state}.rs`、`src/features/application_config/mod.rs`、`src/config/default.yaml`、`src/tray.rs`、`src/features/core_service/mod.rs` |

第一轮：A ✓、B ✓、C ✓、D ✓ 并行 ✓（B 用的是冻结好的契约 ✓，A 的代码还没写也能照契约写 ✓）。
第二轮：E ✓、F ✓、G ✓、H ✓ 并行 ✓（这时 A 已经落地 ✓，C 的 `cell` 助手也有了 ✓）。

## 测试

- `mihomo_controller`：`/proxies` 的字段读得出来 ✓（公共字段 ✓、分组的 `now/fixed/emptyFallback/all` ✓、
  `history` 最后一条当延迟 ✓）；没有字段的代理也不报错 ✓。
- `subscription_manager::nodes`：能力表按名字建 ✓。
- `policy_groups`：`GroupSelection` 的读写 ✓。
- `core_stats`：不见了的连接进 `closed` ✓；`closed` 有上限 ✓。
- `application_config`：新开关的读写 ✓。
- 门禁：fmt ✓、check ✓、test ✓、clippy ✓。
- 手动：节点页看得到最新延迟与能力 ✓；树上有 now/fixed ✓；连接页有已关闭连接 ✓；
  服务能重启 ✓；状态栏不跳 ✓。
