# DataTable 组件支持列宽调整、排序、列顺序与筛选

## 规划

**目标**

现在用 `DataTable` 的两个页面（连接页、日志页）只用到表格的一小部分能力：

- **列宽不能调**：GPUI Kit 的表格有列宽调整（拖动表头右边的把手）和双击
  自动贴合，但两个页面的 delegate 每次 `set_rows` / `set_connections` 之后都调用
  `table.refresh(cx)`，而 `refresh` 会重建列（`prepare_col_groups`），把用户刚刚
  拖出来的列宽丢掉。所以列宽调整实际上是不能用的。
- **排序只有一列能排**：`Column::sortable()` 没有用上，只有「建立时间」一列带了
  `descending()`。表头点击排序要求该列的 `Column::sort` 是 `Some`，否则
  `perform_sort` 直接返回，所以其余列点了没反应。
- **列顺序不能改**：列的顺序是写死的常量数组 `COLUMNS`，delegate 的 `column()` 按
  数组下标返回，用户拖动表头换顺序后，`col_groups` 的顺序变了，而 delegate
  仍然按老下标返回列，于是表头和内容对不上。
- **没有筛选**：连接页只能看到全部连接，日志页只能看到全部日志。

**验收标准**

1. 两个页面的表格都能拖动表头右边的把手调整列宽，双击把手把列宽贴合内容；调整
   之后数据刷新（连接每秒来一次）不会把列宽弹回去。
2. 每个有意义的列都能点表头排序：升序、降序、再点回到默认顺序；排序作用于
   表格里实际显示的那些行。
3. 列可以拖动表头换顺序；换完之后表头和每一行的内容仍然一一对应。
4. 两个页面都有筛选：连接页按关键字筛（来源/目标/域名/协议/链路/规则），日志页
   按关键字筛，并可按级别（错误/警告/信息/调试）筛。
5. 筛选和排序都作用在「表格显示的行」上：先筛出要显示的行，再排序。
6. 这些状态（列宽、列顺序、筛选条件）在同一个表格的生命周期内保持。

**涉及范围**

- 模块 `src/pages/components/data_table.rs`（新增）：两个页面共用的表格外壳——筛选栏、
  列的���义与顺序、列宽的保存。
- 模块 `src/pages/connections.rs`、`src/pages/logs.rs`：改用共用的外壳。

## 设计

### 谁来记列宽和列顺序

GPUI Kit 的表格把这些事分成了两层：

- `TableState` 内部有 `col_groups`，记着**当前**的列宽和列顺序（拖动、换序都改
  这里）。
- `TableDelegate` 提供 `column(col_ix)`，表格每次 `prepare_col_groups` 时按
  `0..columns_count` 逐个问 delegate 要列。

这两层要同步，delegate 就必须按**表格当前的顺序**回答 `column()`。可是 delegate
不知道表格当前的顺序——顺序只在 `TableState` 里。

组件给了两个口子：

- `TableEvent::ColumnWidthsChanged(Vec<Pixels>)`：列宽变了，宽度按当前顺序给出。
- `TableEvent::MoveColumn(from_ix, to_ix)`：列换了位置。

`MoveColumn` 只说「哪一列挪到哪」，不说挪完之后的完整顺序。但���们可以自己维护
顺序：收到 `MoveColumn(from, to)`，就把自己的顺序数组里第 `from` 个挪到第 `to` 个
——和组件内部 `col_groups.remove(from); col_groups.insert(to, ..)` 是同一套算法。

宽度同理：收到 `ColumnWidthsChanged(widths)`，`widths` 是当前顺序下的宽度，按顺序
存下来即可。

所以：**delegate 自己记一份「列的顺序 + 每列的宽度」**，并在收到这两个事件时更新。
表格问 `column(col_ix)` 时，delegate 按自己记的顺序回答。

但 delegate 是被 `TableState` 拥有的，而事件是发给 `TableState` 的。页面拿到
`TableState` 的 `Entity` 后 `subscribe_in` 订阅它，把事件转给 delegate。

**这里有个坑**：`refresh()` 会重建 `col_groups`，把用户拖出来的列宽丢掉。所以
delegate 记的宽度必须在 `column()` 里被用上——`refresh` 之后表格再问 delegate，
delegate 给出的是用户拖出来的宽度，而不是默认宽度。列宽就不会被弹回去了。

同理顺序：`refresh` 之后 `col_groups` 重建，顺序又是 delegate 的顺序。所以 delegate
必须记住用户换过的顺序，并在 `column()` 里按它回答。

### 筛选放在哪

筛选是「哪些行要显示」的事，属于数据，不属于表格的画法。表格的 `rows_count` 和
`render_td` 都是按显示顺序的下标问 delegate 的。

所以：**delegate 记着筛选条件，自己算出要显示的行**，把「显示的行」当成数据来
排序和画。也就是 delegate 内部存两样东西：

- `rows`：全部的行（数据本身）；
- `visible`：筛选之后、排序之后的行下标。

`rows_count` 返回 `visible.len()`，`render_td(row_ix, col_ix)` 画
`rows[visible[row_ix]]`。

排序也一样：现在的 `perform_sort` 直接把 `self.connections` 排了。改成排
`visible`（下标数组），`rows` 保持原样。这样「排序」和「筛选」叠在一起也不会
互相破坏：筛选条件变了，重新算一遍 `visible` 就行。

### 一个共用外壳

两个页面的表格有很多一样的地方：筛选栏、列的定义与顺序、宽度的保存。与其在两个
页面各写一遍，不如抽一个模块出来：

`src/pages/components/data_table.rs`：

- `TableColumn`：一列的定义（键、名字、默认宽度、能不能排、能不能调宽、能不能
  挪、固定的哪边）。
- `TableShell`：表格的共用外壳，记着列的顺序和宽度，还有筛选条件。
- `filter_bar`：筛选栏（一个输入框 + 清空按钮）。

页面自己的 delegate 只负责「这一行这一列画什么」，其余都交给外壳。

### 筛选的样子

- **连接页**：一个输入框，按关键字筛（来源/目标/域名/协议/链路/规则里任意一个
  含关键字就留着）。空着就是全部。
- **日志页**：一个输入框 + 一排级别按钮（全部 / 错误 / 警告 / 信息 / 调试）。
  级别按钮是单选：选中「全部」时不按级别筛。

关键字怎么算「含有」：转成小写再找子串，这样「error」也能找到「ERROR」。

### 列宽与顺序存在哪

存在 `TableShell` 里，跟着 `TableState` 一起活。`TableState` 是
`window.use_keyed_state` 里的，窗口开着就在，窗口关了重开就没有了。

要不要存到磁盘？这次**不存**：

- 列宽和列顺序是「这个窗口里怎么摆」的偏好，不是配置。存到磁盘就要定格式、
  加配置项、写进程序配置页，多一堆事。
- 用户重开窗口，列宽回到默认，是可以接受的（很多应用就是这样）。
- 筛选条件同理，关掉窗口就没了。

等用户真的抱怨「每次重开都要重新调」，再存。

### 日志页的级别筛选放哪

级别是数据的一列（`level`），所以级别筛选属于 delegate 的事：它算出 `visible` 时
把级别条件也算进去。外壳只管关键字输入框和级别按钮，画出来交给 delegate。

不过两个页面的级别不一样（连接页没有级别）。所以外壳的筛选栏做成通用的：

- 一个关键字输入框；
- 可选的「分组筛选」按钮组（`Vec<(&str, &str)>`——按钮上的字和它的值）。

日志页传级别按钮组，连接页不传。

## 编码

1. 新增 `src/pages/components/data_table.rs`：
   - `TableColumn`：一列的定义。
   - `TableShell`：列的顺序与宽度、筛选条件；`columns()` 给出按当前顺序的
     `Vec<Column>`；`on_event` 处理 `ColumnWidthsChanged` 和 `MoveColumn`；
     `filter_bar()` 画出筛选栏。
   - 纯函数：关键字匹配、级别筛选。
2. `src/pages/connections.rs`：delegate 改用外壳；按关键字筛；每个有意义的列
   可排序；列宽与顺序由外壳记着。
3. `src/pages/logs.rs`：同上，另加级别筛选。

## 测试

- `data_table.rs` 的单元测试：
  - 关键字匹配不区分大小写；空关键字是全部。
  - 级别筛选只留选中的级别。
  - 列宽按事件更新；换序后顺序数组对得上。
  - 筛选 + 排序叠在一起：筛完再排，显示的行还是筛出来的那些。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 手动：跑起来拖列宽、点表头排、拖表头换顺序、打字筛选，看是否对得上。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/ui-map.md`：连接页和日志页的说明
- `docs/ui-map.md` 的 `ui-regions.json` 不动（没有新的区域）
- `docs/designs/data-table-columns-and-filtering.md`：设计（组件边界、状态归属、
  数据流、判定规则）
- 本文件

## 风险

- **delegate 的顺序和表格的顺序对不上**：这是整个改动最容易出错的地方。表格问
  `column(col_ix)` 拿到的 `col_ix` 是**表格当前的顺序**下的下标，delegate 必须按
  自己记的顺序回答。单元测试要专门盯住这个。
- **刷新把列宽弹回去**：`refresh` 重建列。delegate 记的宽度必须在 `column()` 里
  用上。
- **筛选和排序打架**：排序排的是下标数组，不是数据本身，这样两边不互相破坏。
- **固定列不能换到中间**：GPUI Kit 里左固定列必须在最前、右固定列必须在最后。
  用户拖动时组件自己会拦（`drag_gap_at` 按区域算），delegate 收到的
  `MoveColumn` 不会越界。

## 实施结果

改动落在三个文件加一个新模块：

- 新模块 `src/pages/components/data_table.rs`：`TableColumn`（一列的定义）、
  `TableShell`（列的顺序与宽度、排序、筛选）、`ShellDelegate`（delegate 的约定）、
  `TableControls`（筛选栏，并把表格的事件转给外壳）、`contains_ignore_case`。
- `src/pages/connections.rs`、`src/pages/logs.rs`：delegate 改成「全部的行 + 显示
  的行的下标」，每列可排序，两页各有筛选。

和计划相比有两处不同：

1. **不再调用 `TableState::refresh()`**。列的定义没有变，重建列只会把正在拖的
   列宽打断（连接每秒来一次，页面每秒重画一次）。宽度由外壳记着，`column()`
   会交回去，所以不刷新也不会丢。
2. **排序的循环用组件自带的**：降序 → 升序 → 回到默认顺序。第一次点是降序。

列宽、列顺序和筛选条件都**不写到磁盘**，只跟着窗口活着。

