# 默认配置换成给的那份、图标集加上 Qure 彩色图标

> 后来又退回去了：mihomo 的默认设置 ✓ 回到程序自己那份 ✓（这一轮只留下默认分组和默认规则 ✓）。

## 规划

**目标**

1. 用户给的那份 mihomo 配置 ✓ 变成程序的**默认配置** ✓：
   - mihomo 层面的设置 ✓（`profile` ✓、`dns` ✓、`tun` ✓、`ntp` ✓、`sniffer` ✓、`geox-url` ✓、
     `routing-mark` ✓、`geo-auto-update` ✓、`rule-providers` ✓）。
   - `proxy-groups` ✓ **只取分组配置** ✓（名字 ✓、类型 ✓、测速地址 ✓、间隔 ✓、懒惰模式 ✓、图标 ✓），
     **里面的代理由程序自己生成** ✓（成员是「默认节点」✓）。
   - `rules` ✓ 变成程序**默认的路由规则** ✓。
2. 程序支持**规则集**（`RULE-SET` ✓）✓：路由规则多一种类型 ✓，规则集写进运行时配置 ✓。
3. 规则支持 **不解析域名**（`no-resolve` ✓）✓。
4. 图标集里加上 **Qure 彩色图标包** ✓（310 个图标 ✓）。

**验收标准**

1. 新的安装打开时 ✓：策略组页有给的那几个分组 ✓（图标 ✓、测速地址 ✓），路由规则页有给的那几条规则 ✓，
   规则集的几条也在 ✓。
2. 规则集 ✓：规则类型里能选「规则集」✓，写上规则集的名字 ✓ → 运行时配置里是
   `RULE-SET,hk-media,华语媒体` ✓；规则集本身写进运行时配置 ✓（内核自己去下载 ✓）。
3. 不解析域名 ✓：规则编辑器里有一个「不解析域名」✓ → 运行时配置里那条规则多一个 `,no-resolve` ✓。
4. 图标选择器里多一个「Qure 彩色图标」分组 ✓，里面是那 310 个图标 ✓；能搜到 ✓；能选中存下来 ✓。
5. 已经装好的程序**不动**它的分组和规则 ✓（只给新的数据库放默认的 ✓）。
6. 程序还是能起来 ✓：新的默认配置写出来的运行时配置 ✓ 通过内核的校验 ✓（`mihomo -t` ✓）。

**影响范围**

- `src/config/default.yaml`：mihomo 的默认设置 ✓。
- `src/config/default_policy.yaml`（新）：默认分组和默认规则的来源 ✓。
- `src/config/icons/QureColor-All.json`（新）：Qure 图标包 ✓。
- `src/features/default_policy/`（新）：读默认分组和默认规则 ✓、写进数据库 ✓。
- `src/features/routing_rules/mod.rs`：多一种规则类型 ✓、多一个「不解析域名」✓。
- `src/features/subscription_manager/store.rs`：数据库多一列 ✓。
- `src/features/icons/mod.rs`：多一个图标包 ✓。
- `src/features/mihomo_config/mod.rs`：读出规则集的名字 ✓。
- `src/pages/policy_groups/rules.rs`：规则编辑器 ✓。
- `src/app.rs`：启动时放默认分组和规则 ✓。
- 页面 ID、区域 ID 没改 ✓（`page.policy_groups` ✓ 的编辑器多了一个开关 ✓）。

**风险**

- 默认配置变了 ✓ → 已经在用的机器也会用新的默认值 ✓（除非自己改过 ✓）→ 所以要过一遍内核的校验 ✓。
- 规则集要内核自己去下载 ✓ → 第一次可能慢一点 ✓。
- 「不解析域名」要多一列 ✓ → 数据库要升一级 ✓。

**回退**

默认配置换回原来的 ✓；默认分组和规则不写进数据库 ✓；规则集和不解析域名去掉 ✓。

## 设计

见 `docs/designs/default-config-and-icon-pack.md` ✓。

## 编码

1. 默认的 mihomo 设置 ✓。
2. 默认分组和默认规则 ✓（新模块 ✓）。
3. 规则集 ✓、不解析域名 ✓。
4. Qure 图标包 ✓。
5. 规则编辑器 ✓。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：新装的库里有默认分组和默认规则 ✓；规则集和不解析域名写对了 ✓；图标集里有 Qure 那一组 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/default-config-and-icon-pack.md`、
  `docs/designs/default-config-and-icon-pack.md` ✓
