# 规则集放进规则里、附加参数、图标集没出来

## 规划

**目标**

1. **规则集不再混在 mihomo 配置里** ✓：改成在添加「规则集」这种路由规则的时候 ✓，
   选它的 url ✓、behavior ✓、format ✓、interval ✓ 等信息 ✓（见
   <https://wiki.metacubex.one/config/rule-providers/> ✓）。规则集本身由程序写进运行时配置 ✓。
2. **凡是关于目标 IP 的规则都要有附加参数** ✓：`no-resolve` ✓ 和 `src` ✓
   （见 <https://wiki.metacubex.one/config/rules/> ✓）。
3. **新加的图标集要真的显示出来** ✓。

**验收标准**

1. 「程序配置」页里**没有**规则集那一组了 ✓（它不再属于 mihomo 配置 ✓）。
2. 路由规则的编辑器里 ✓，类型选了「规则集」✓ → 出现规则集的那些字段 ✓
   （名称 ✓、类型 ✓、URL ✓、行为 ✓、格式 ✓、更新间隔 ✓、路径 ✓）✓；
   保存之后 ✓，运行时配置里有 `rule-providers` ✓（名字是规则的匹配内容 ✓）✓，
   内核认这份配置 ✓（`mihomo -t` ✓）。
3. 关于目标 IP 的规则 ✓（IP 网段 ✓、IP 后缀 ✓、IP 所属 ASN ✓、国家代码 ✓、规则集 ✓）
   的编辑器里 ✓ 有「附加参数」✓（不解析域名 ✓、匹配来源 IP ✓）✓；
   写进内核时 ✓，那一行后面多 `,no-resolve` ✓ 或 `,src` ✓。
4. 图标选择器里能看见「Qure 彩色图标」那一组 ✓（现在被旧的缓存盖住了 ✓ → 缓存和内置的合起来 ✓）。
5. 已经在用的机器 ✓：它的分组和规则不动 ✓；规则集的字段空了的话 ✓，那条规则就还是老的写法 ✓。

**影响范围**

- `src/features/routing_rules/mod.rs`：规则的模型 ✓（规则集 ✓、附加参数 ✓）。
- `src/features/routing_rules/store.rs`、`src/features/subscription_manager/store.rs`：
  数据库多两列 ✓（规则集 ✓、来源 IP ✓）。
- `src/features/runtime_config/mod.rs`：运行时配置里写 `rule-providers` ✓。
- `src/features/mihomo_config/mod.rs`：规则集不再是用户自己写的 ✓（生成的 ✓）。
- `src/config/default.yaml`：去掉规则集那一段 ✓。
- `src/config/default_policy.yaml`：规则集的设置留着 ✓（新的安装要用 ✓）。
- `src/features/default_policy/mod.rs`：把规则集的设置装到规则上 ✓。
- `src/pages/policy_groups/rules.rs`：规则编辑器 ✓。
- `src/features/icons/mod.rs`：图标集的缓存 ✓。
- 页面 ID、区域 ID 没改 ✓（`page.policy_groups` 的编辑器多了几项 ✓）。

**风险**

- 规则集的名字是规则的匹配内容 ✓ → 两条规则用同一个名字 ✓ → 运行时配置里只写一份 ✓。
- `src` 这个参数 ✓ → 内核会顺带把「不解析域名」也打开 ✓（内核的规矩 ✓）。
- 旧的图标缓存 ✓ → 里面没有 Qure 的图标 ✓ → 所以要用的时候 ✓ 得把它和内置的合起来 ✓。

**回退**

规则集退回 mihomo 配置里 ✓；附加参数去掉 ✓；图标集退回只读缓存 ✓。

## 设计

见 `docs/designs/rule-sets-and-rule-params.md` ✓。

## 编码

1. 规则的模型 ✓（规则集 ✓、附加参数 ✓）。
2. 数据库 ✓。
3. 运行时配置写 `rule-providers` ✓。
4. 规则编辑器 ✓。
5. 图标集的缓存 ✓。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：规则编辑器里能填规则集 ✓、能填附加参数 ✓；图标选择器里有 Qure 那一组 ✓。

## 文档

- `CHANGELOG.md` ✓
- `README.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/rule-sets-and-rule-params.md`、
  `docs/designs/rule-sets-and-rule-params.md` ✓
