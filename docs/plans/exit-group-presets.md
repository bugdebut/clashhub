# 预置的出口分组（正则条件）

## 规划

**问题**

程序里的出口分组 ✓ 只能按「包含 / 不包含 / 等于 / 开头是 / 结尾是 / 属于其一」这样的条件挑节点 ✓，
没有正则 ✓。用户给了一份常用的分组清单 ✓（33 个 ✓：地区 ✓、线路类型 ✓、倍率 ✓、用途 ✓），
每一条都是一条正则 ✓，作用在节点名称上 ✓。

**目标**

1. 出口分组能用正则挑节点 ✓。
2. 程序预置那 33 个分组 ✓，装好就能用 ✓。
3. 预置的分组就是普通的分组 ✓：能改名 ✓、能改条件 ✓、能禁用 ✓、能删除 ✓。
4. 机器上已有的分组和规则 ✓ 不受影响 ✓。

**验收标准**

1. 条件多一个运算符「正则匹配」✓，它在「节点名称」这个字段上有 ✓。
2. 正则写得不对时 ✓，保存前就报错 ✓（说清是哪一条 ✓）。
3. 预置清单在 `src/config/default_exit_groups.yaml` ✓，名字和正则与用户给的清单一字不差 ✓。
4. 新的安装 ✓：第一次启动就把预置的分组写进数据库 ✓（和默认策略一起 ✓）。
5. 已有的安装 ✓：出口分组页多一个「导入预置分组」按钮 ✓，把没有的补上 ✓，
   已经有的分组不动 ✓。
6. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、`cargo clippy
   --all-targets --all-features -- -D warnings` ✓ 全过 ✓。

**影响范围**

- `Cargo.toml`：新依赖 `fancy-regex` ✓（它支持前后查找 ✓，用户清单里「AI 专用」那条要用 ✓）。
- `src/features/node_groups/mod.rs`：新的运算符 ✓、正则的匹配 ✓、编译结果的缓存 ✓、
  保存前的校验 ✓。
- `src/features/node_groups/preset.rs`（新）：读预置清单 ✓、把没有的补上 ✓。
- `src/config/default_exit_groups.yaml`（新）：预置清单 ✓。
- `src/pages/policy_groups/exits.rs`：运算符多一项 ✓、多一个「导入预置分组」按钮 ✓。
- `src/app.rs`：新的安装把预置分组写进去 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 正则比「包含」慢 ✓：每个节点每条条件都要比一次 ✓ → 编译结果要缓存 ✓，
  编译一次之后比的是编好的正则 ✓。
- 前后查找（`(?!)`）是回溯的 ✓ → 写得不好的正则会慢 ✓ → `fancy-regex` ✓ 自带回溯上限 ✓，
  超了就当这条不匹配 ✓。
- 预置的分组会让运行时配置多 33 个策略组 ✓（默认节点 ✓ 会收着它们 ✓）。
- 已有的安装 ✓：点一次「导入预置分组」✓ 就会多 33 个分组 ✓，名字和机器上已有的不一样 ✓
  （用户自己起的「HK香港」✓ 和预置的「香港」✓ 是两个分组 ✓，各挑各的节点 ✓）。

**回退**

把 `fancy-regex` 从 `Cargo.toml` 去掉 ✓，运算符和预置清单删掉 ✓；
已经写进数据库的分组 ✓ 是普通分组 ✓，留着也没关系 ✓；没有数据迁移 ✓。

## 设计

见 `docs/designs/exit-group-presets.md` ✓。

## 编码

1. `Cargo.toml`：加 `fancy-regex` ✓。
2. `src/features/node_groups/mod.rs`：`Matches` 运算符 ✓、匹配 ✓、缓存 ✓、校验 ✓。
3. `src/config/default_exit_groups.yaml`：预置清单 ✓。
4. `src/features/node_groups/preset.rs`：读清单 ✓、补齐 ✓。
5. `src/pages/policy_groups/exits.rs`：按钮 ✓。
6. `src/app.rs`：新的安装写预置分组 ✓。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 单元测试 ✓：正则匹配 ✓、正则不通配大小写 ✓（模式自己说了算 ✓）、写错的正则不匹配 ✓、
  写错的正则保存前被拦下来 ✓；预置清单 ✓：33 个 ✓、名字和正则一字不差 ✓、每个都能编过 ✓。
- 手动：出口分组页 ✓ 能导入预置分组 ✓；分组编辑器里 ✓ 能选「正则匹配」✓；
  分组卡片 ✓ 能禁用 ✓、能编辑 ✓。

## 文档

- `docs/technology/stack.md`：`fancy-regex` ✓
- `docs/decisions/0035-regex-for-exit-groups.md` ✓
- `CHANGELOG.md` ✓
- `README.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/exit-group-presets.md`、`docs/designs/exit-group-presets.md` ✓
