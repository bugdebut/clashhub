# 插入位置看得见、激活的成员高亮、内置的分组也能编辑

## 规划

**目标**

1. 拖拽的时候能看清楚会插到哪里 ✓（一条线 ✓），也能插到两张卡片**之间** ✓。
2. 策略分组里**正在用**的那张成员卡片要高亮 ✓。
3. 「漏网之鱼」和「默认节点」也能像自定义分组那样编辑 ✓。

**验收标准**

1. 拖动的时候，两个卡片之间有一条线 ✓，指着哪条线就插在那里 ✓。
2. 指针在两张卡片**中间的空隙**里 ✓，也算一个位置 ✓（插在那条缝里 ✓）。
3. 策略分组展开以后 ✓，内核正在用的那张成员卡片边框是亮的 ✓；出口分组也一样 ✓。
4. 「漏网之鱼」右键有「编辑分组」✓，对话框里能加能删成员 ✓（出口分组 ✓ 和「默认节点」✓）✓，
   保存以后运行时配置跟着变 ✓。
5. 「默认节点」右键的「编辑策略」能改它的成员 ✓，而且不会把它自己装进自己 ✓。
6. 内置的两个分组还是不能删 ✓、不能拖 ✓。

**影响范围**

- `src/pages/policy_groups/mod.rs`：落点的算法 ✓、那条线 ✓。
- `src/pages/policy_groups/{groups,exits,rules}.rs`：三个拖拽 ✓。
- `src/features/{policy_groups,node_groups,routing_rules}/mod.rs`：多记一个「正在拖的是哪张」✓。
- `src/pages/components/node_card.rs`：卡片能高亮 ✓。
- `src/features/policy_groups/mod.rs`：`existing_members` ✓（内置的分组永远留着 ✓）。
- `src/app.rs`：内置的分组读出来 ✓、没有就建一个 ✓、存回去 ✓。
- `src/features/runtime_config/mod.rs`：内置的兜底组的成员 ✓。
- `src/pages/policy_groups/fallback.rs`：内置兜底组的编辑器 ✓（新文件 ✓）。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 内置的兜底组要存下来 ✓（它以前不存 ✓）→ 存成一个自己的分组 ✓（列表里不显示 ✓）。
- 编辑器里把它自己装进自己 ✓ → 内核不认 ✓（转圈 ✓）→ 编辑器里不放它自己 ✓。

**回退**

拖拽的线 ✓、高亮 ✓、内置分组的编辑器 ✓ 各自都能单独去掉 ✓。

## 设计

见 `docs/designs/insertion-line-active-member-and-builtin-editors.md` ✓。

## 编码

1. 落点：线的位置 ✓、缝也算位置 ✓。
2. 卡片：正在用的那张高亮 ✓。
3. 内置的两个分组：编辑 ✓、存 ✓、运行时配置跟着变 ✓。

## 测试

- 单元测试：落点的算法 ✓；运行时配置里内置兜底组的成员 ✓；内置组不装自己 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：内核认得新的运行时配置 ✓（`mihomo -t` ✓）；拖拽把国外网站放到了媒体前面 ✓（数据库里看得到 ✓）。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/insertion-line-active-member-and-builtin-editors.md`、
  `docs/designs/insertion-line-active-member-and-builtin-editors.md` ✓
