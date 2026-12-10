# 默认策略：图标、内置组的默认选择与出口分组的类型

## 规划

**目标**

三件事：

1. 内置的两个分组（默认节点、漏网之鱼）用 `default_policy.yaml` 里写的图标 ✓；
   现在它们没有图标 ✓（内置组是程序自己建的 ✓，图标被漏掉了 ✓）。
2. 程序的默认策略改成：
   - 策略组：全部「手动选择」✓；「国内网站」有 `default-selected: DIRECT` ✓，
     其他分组没有这个字段 ✓（不指定 ✓）。
   - 出口组：地区国家分组「自动选择」✓（`url-test` ✓），其他分组「手动选择」✓
     （`select` ✓），都没有 `default-selected` ✓。
3. 用最新构建的包启动 ✓。

**验收标准**

- 策略组页：默认节点与漏网之鱼有图标 ✓（本机也看得见 ✓）。
- 新的安装：默认策略文件里「国内网站」写着 `default-selected: DIRECT` ✓，
  其他策略组没有 ✓；出口分组的国家分组是 `url-test` ✓，其他是 `select` ✓。
- 运行配置里：策略组有默认选择时写出 `default-selected` ✓，没有时不写 ✓。
- 四道门禁全绿 ✓。

**不做的事**

- 不在程序里另写一套默认策略 ✓：还是那两个文件 ✓（`default_policy.yaml` ✓ 与
  `default_exit_groups.yaml` ✓）。
- 不动用户已有的分组 ✓：机器上已有的分组是用户的 ✓，要回到默认策略由用户自己
  按「应用内置预设」✓（预置里带上出口分组 ✓，那一下就把默认策略整个装回去 ✓）。

## 设计

见 `docs/designs/default-policy-default-selected.md`。

## 风险

- `default-selected` 是内核的字段 ✓（mihomo v1.19.34 的二进制里有这个字 ✓），
  程序这边只是把它写进 `proxy-groups` ✓；写错的名字内核会认不出来 ✓，所以值只
  取内核认得的 `DIRECT` 与 `REJECT` ✓。
- 数据库要加一列 ✓（`policy_groups.default_selected` ✓），跟着 schema 版本走 ✓
  （14 → 15 ✓），旧库启动时自动升级 ✓。
