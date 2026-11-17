# 拖拽能插到任何位置、手选组内的成员、流量和内存走 ws

## 规划

**目标**

1. 拖拽排序：把一张卡片拖到**任何**别的卡片的前面或后面 ✓（现在只能跟下面那张换 ✓，往上是
   不动的 ✓）。策略分组 ✓、出口分组 ✓、路由规则 ✓ 都一样 ✓。
2. 能手动选一个组里的成员 ✓：点了哪张卡片 ✓，这个组的流量就走那个成员 ✓（内核的 `select` ✓）。
3. 流量和内存 ✓：确认是走 WebSocket ✓（已经是了 ✓，说明清楚 ✓）。

**验收标准**

1. 把「AI」拖到「媒体」上面 ✓ → AI 在媒体前面 ✓；拖到「国外网站」下面 ✓ → AI 在它后面 ✓。
2. 内置的「默认节点」永远在最前 ✓：拖不上去 ✓（它是内置的 ✓）。
3. 出口分组和路由规则也一样 ✓。
4. 展开策略组 ✓，点其中一个成员卡片 ✓ → 内核改用它 ✓ → 卡片上显示的那个成员跟着变 ✓。
5. 展开出口分组 ✓，点其中一个节点 ✓ → 这个出口分组改用它 ✓。
6. 流量和内存是内核用 WebSocket 推过来的 ✓（`GET /traffic` ✓、`GET /memory` ✓，升级成
   WebSocket 之后内核一直推 ✓）。

**影响范围**

- `src/pages/policy_groups/mod.rs`：落点的算法 ✓。
- `src/pages/policy_groups/{groups,exits,rules}.rs`：三个拖拽 ✓。
- `src/features/{policy_groups,node_groups,routing_rules}/mod.rs`：拖拽的起点字段去掉 ✓。
- `src/features/mihomo_controller/mod.rs`：让内核换成员 ✓。
- `src/app.rs`：换成员的动作 ✓。
- `src/pages/components/node_card.rs`：卡片能点 ✓。
- `src/pages/policy_groups/{groups,exits}.rs`：成员卡片能点 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 拖拽：内核的拖拽事件是**捕获**阶段发的 ✓ → 每一张卡片的处理器都会被叫到 ✓ → 谁最后说话
  算数 ✗ → 以前的结果是「一直跟下面那张换」✓。所以处理器要先看指针是不是在自己身上 ✓。
- 换成员：内核没开 ✓ → 点了没用 ✓ → 卡片上要说得清楚 ✓（没开内核就不给点 ✓）。

**回退**

拖拽的落点改回按移动的距离算 ✓；换成员的入口去掉 ✓。

## 设计

见 `docs/designs/drag-insert-and-pick-member.md` ✓。

## 编码

1. 落点：指针在哪张卡片上 ✓，就在它前面还是后面 ✓。
2. 三个列表都用它 ✓。
3. 内核换成员 ✓（`PUT /proxies/{组}` ✓）。
4. 成员卡片能点 ✓。

## 测试

- 单元测试：落点的算法 ✓（往上 ✓、往下 ✓、自己 ✓、内置的固定在最前 ✓）。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：换成员 ✓（用内核的接口直接试过 ✓：`PUT /proxies/媒体` ✓，内核改成了那个成员 ✓；
  程序走的是同一条路 ✓，用一次临时的调用试过 ✓）；流量和内存走 ws ✓（图上有数据 ✓，样本是内
  核推过来的 ✓）；拖拽 ✗ 没法用合成的鼠标事件试 ✓（按了没反应 ✓），所以靠内核的源码 ✓
  （拖拽移动是捕获阶段发的 ✓，每一张卡片都会被叫到 ✓）和单元测试 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/drag-insert-and-pick-member.md`、
  `docs/designs/drag-insert-and-pick-member.md` ✓
