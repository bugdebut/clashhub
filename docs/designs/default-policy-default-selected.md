# 设计：默认策略的图标、内置组的默认选择与出口分组的类型

## 概念

内核的代理组（`proxy-groups`）有三件事与本设计有关：

| 字段 | 是什么 |
|---|---|
| `icon` | 图标地址 ✓，客户端自己去取 ✓ |
| `type` | 组的类型：`select`（手动选择 ✓）、`url-test`（自动选择 ✓）、`fallback`、`load-balance` |
| `default-selected` | 组一开始指着哪个成员 ✓：有值就指着它 ✓，没有就由内核自己挑第一个 ✓ |

程序这边对应两个模型：

```rust
PolicyGroup { icon: Option<String>, default_selected: Option<String> }   // 策略组
NodeGroup   { icon: Option<String> }                                    // 出口分组
```

`default-selected` 存在策略组上 ✓：出口分组是按条件挑节点的 ✓，它一开始指着谁
没有意义 ✓，所以那一列只有策略组有 ✓。

## 默认策略的文件

还是那两个文件 ✓：

| 文件 | 放着什么 |
|---|---|
| `src/config/default_policy.yaml` | 策略组（名字、类型、测速地址、间隔、懒惰、图标、默认选择）+ 规则 |
| `src/config/default_exit_groups.yaml` | 出口分组（名字、正则、图标、类型） |

两个文件都是 mihomo 的格式 ✓，所以字段名与内核一样 ✓：`icon` ✓、`type` ✓、
`default-selected` ✓。

### 策略组

全部是 `type: select` ✓（手动选择 ✓）。「国内网站」多一个：

```yaml
  - name: 国内网站
    type: select
    default-selected: DIRECT
```

其他的策略组没有这个字段 ✓（不指定 ✓，内核自己挑第一个 ✓，也就是内置的默认节点 ✓）。

### 出口分组

地区国家分组是 `type: url-test` ✓（自动选择 ✓，内核按延迟挑 ✓），其他分组是
`type: select` ✓（手动选择 ✓）。都没有 `default-selected` ✓。

### 两个内置的分组

「默认节点」与「漏网之鱼」是程序自己建的 ✓，不在 `proxy-groups` 的种子里 ✓
（`default_policy::groups()` 跳过它们 ✓）。它们的图标也从文件里拿 ✓：

```rust
default_policy::builtin_icon(DEFAULT_GROUP_NAME)   // 默认节点的图标
default_policy::builtin_icon(FALLBACK_EXIT_NAME)   // 漏网之鱼的图标
```

文件里 `default_policy.yaml` 的「默认节点」与「漏网之鱼」都写着图标 ✓。

## 数据流

### 读

`default_policy::groups()` 读 `proxy-groups` 里的每一项 ✓：

- 名字 ✓、类型 ✓（`select`/`url-test`/`fallback`/`load-balance` ✓）、测速地址 ✓、
  间隔 ✓、懒惰 ✓、图标 ✓、默认选择 ✓；
- 成员不由文件给 ✓（成员是程序自己的数据 ✓）。

两个内置组被跳过 ✓，但它们的图标要用 ✓ → `builtin_icon()` 另外读 ✓。

`node_groups::preset::groups()` 读 `default_exit_groups.yaml` ✓：名字 ✓、正则 ✓、
图标 ✓、类型 ✓。

### 存

`policy_groups` 表加一列 ✓（schema 版本 14 → 15 ✓）：

```sql
ALTER TABLE policy_groups ADD COLUMN default_selected TEXT NOT NULL DEFAULT '';
```

空串就是「不指定」✓。预设文件里也是同一个字段 ✓（`PolicyGroupFile` ✓），
旧文件没有这一项 ✓，读出来就是「不指定」✓。

### 写进运行配置

`runtime_config` 写 `proxy-groups` 时 ✓，策略组有默认选择就多写一个字段 ✓：

```yaml
proxy-groups:
  - name: 国内网站
    type: select
    default-selected: DIRECT
    proxies: [ … ]
```

没有就不写 ✓（内核自己挑第一个 ✓）。

出口分组那边不写这个字段 ✓（它没有这个属性 ✓）。

## 内置组的图标怎么补上

`app.rs` 的 `ensure_default_group()` 建这两个内置组 ✓。建的时候带上文件里的图标 ✓；
已经有的内置组没有图标 ✓ → 也补上 ✓（内置组是程序自己的 ✓，图标该由程序给 ✓），
写回库里 ✓。

## 内置预设

「内置预设」是程序的默认策略 ✓：策略组 ✓ + 规则 ✓ + **出口分组** ✓。

出口分组以前不在预置里 ✓（预置里的出口分组是空的 ✓），是因为出口分组是用户自己的 ✓。
现在预置带上的是 `default_exit_groups.yaml` 里的那些 ✓ —— 那也是程序自己的默认 ✓，
所以预置里带上它们 ✓，用户按「应用内置预设」就能把整套默认策略装回去 ✓。

## 边界

- 只有策略组有默认选择 ✓（出口分组没有 ✓）。
- 值只取内核认得的名字 ✓：`DIRECT` 与 `REJECT` ✓（每个策略组都自带这两个 ✓）。
- 用户已有的分组不动 ✓：机器上已有的分组是用户的 ✓；要回到默认策略由用户自己
  按「应用内置预设」✓（那一下会先给出行列的差异 ✓）。
