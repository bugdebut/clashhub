# 节点页面改成表格

## 规划

**问题**

节点页现在画的是卡片网格 ✓（一行三张 ✓，窗口窄时两张、一张 ✓）。节点多起来以后 ✓，
一页放不下多少 ✓，要找���个节点要滚很久 ✓。程序里已经有表格组件 ✓（日志页 ✓、测试页 ✓ 在用 ✓），
它有列 ✓、列宽 ✓、关键字筛选 ✓ 和排序 ✓。

**目标**

1. 节点页改用表格 ✓（`DataTable` ✓）。
2. 功能逻辑不变 ✓：订阅的标签页 ✓、排序菜单 ✓、测延迟 ✓、单节点测速 ✓、测速设置 ✓、
   各种提醒 ✓（内核没起 ✓、节点少了 ✓、订阅的问题 ✓）、空状态 ✓。

**验收标准**

1. 节点页画的是表格 ✓。
2. 列 ✓：名称 ✓、延迟 ✓、协议 ✓、订阅 ✓、能力 ✓（UDP / XUDP ✓）。
3. 现有的功能都还在 ✓：
   - 标签页 ✓（全部 ✓ + 每个订阅 ✓）；
   - 排序 ✓：点表头就排 ✓（名称 ✓ 和延迟 ✓ 两列 ✓，再点一次换方向 ✓），
     菜单 ✓ 里也有 ✓（名称 A→Z ✓、名称 Z→A ✓、延迟从低到高 ✓、延迟从高到低 ✓），
     两边说的是同一件事 ✓（点表头 ✓ 菜单也跟着变 ✓，选择也记下来 ✓）；
   - 「测试延迟」✓（整批 ✓）、「测速设置」✓；
   - 点某一行的延迟 ✓ → 只测那个节点 ✓（测的时候那一格转圈 ✓）；
   - 提醒 ✓：内核没起 ✓、有订阅的节点内核里没有 ✓、订阅的问题 ✓、测速出错 ✓；
   - 空状态 ✓：内核里没有节点 ✓、内核没起 ✓、读不到节点 ✓。
4. 延迟的颜色 ✓（绿 / 黄 / 红 ✓）和「未测试」✓ 跟卡片里一样 ✓。
5. 表格自己的本事 ✓ 用上了 ✓：
   - 虚拟滚动 ✓（只画看得见的行 ✓，节点多的时候也不卡 ✓）；
   - 点表头排序 ✓；
   - 关键字筛选 ✓（表上面那个框 ✓）：打几个字就只剩合适的行 ✓；
   - 滚动条一直看得见 ✓（知道下面还有东西 ✓）。
5. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、`cargo clippy
   --all-targets --all-features -- -D warnings` ✓ 全过 ✓。

**影响范围**

- `src/pages/nodes.rs` → `src/pages/nodes/mod.rs` ✓（页面搬进目录 ✓，模块名不变 ✓）。
- `src/pages/nodes/table.rs`（新）：表格的委托 ✓（列 ✓、单元格 ✓、筛选 ✓）。
- `src/pages/components/node_card.rs`：延迟那两样 ✓（文字和颜色 ✓）变成公开的 ✓，
  表格里也用 ✓。
- 页面 ID 不变 ✓（`page.nodes` ✓）；区域 ID 不变 ✓。

**风险**

- 名字在窄列里会被截断 ✓ → 悬停看全名 ✓（卡片里也是悬停看全名 ✓）。
- 列宽是用户拖出来的 ✓ → 第一次看是默认值 ✓。
- 表格的行数是组件给的 ✓ → 筛选之后 ✓ 行数变了 ✓，组件要重新读一遍 ✓（`refresh` ✓）。

**回退**

把 `src/pages/nodes/` 换回 `src/pages/nodes.rs` ✓，卡片网格 ✓ 就回来了 ✓；没有数据迁移 ✓。

## 设计

见 `docs/designs/nodes-table.md` ✓。

## 编码

1. `src/pages/nodes/mod.rs`：页面 ✓，卡片网格换成表格 ✓。
2. `src/pages/nodes/table.rs`：委托 ✓（列 ✓、单元格 ✓、筛选 ✓、排序 ✓）。
3. `src/pages/components/node_card.rs`：延迟的文字和颜色 ✓ 公开 ✓。
4. `src/features/subscription_manager/nodes.rs`：多一个排序 ✓（延迟从高到低 ✓）。
5. `src/pages/components/data_table.rs`：筛选之后 ✓ 表格要重新读一遍 ✓（`refresh` ✓）。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 单元测试 ✓：列 ✓、筛选 ✓（关键字 ✓）、能力那一列的文字 ✓。
- 手动：节点页 ✓ 画的是表格 ✓；标签页 ✓、排序 ✓、测延迟 ✓、点延迟测单个节点 ✓。

## 文档

- `docs/ui-map.md`：节点页 ✓
- `CHANGELOG.md` ✓
- `README.md` ✓
- `docs/plans/nodes-table.md`、`docs/designs/nodes-table.md` ✓
