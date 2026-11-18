# 规则集放进规则里、附加参数、图标集没出来：设计

## 一、规则集是规则的一部分

### 为什么

规则集 ✓（`rule-providers` ✓）本来是 mihomo 配置里的一段 ✓。但规则集只有被规则指着的时候才有用 ✓，
而规则是程序自己的数据 ✓（在数据库里 ✓）→ 规则集跟着规则走 ✓ 才说得通 ✓。

所以 ✓：

- 规则集 ✓ 不再是 mihomo 配置的一部分 ✓ → 「程序配置」页里没有它了 ✓。
- 路由规则的类型 ✓ 多了一种「规则集」✓ → 编辑器里 ✓ 填它的设置 ✓。
- 程序 ✓ 把这些设置 ✓ 写成运行时配置里的 `rule-providers` ✓（和 `rules` ✓、`proxy-groups` ✓ 一样 ✓，
  是程序自己写的那部分 ✓）。

### 规则集长什么样

mihomo 的规则集 ✓（<https://wiki.metacubex.one/config/rule-providers/> ✓）：

| 字段 | 程序里的地方 |
|---|---|
| 名字 | 规则的**匹配内容** ✓（规则的写法是 `RULE-SET,名字,目标` ✓） |
| `type` | `http` ✓ / `file` ✓ / `inline` ✓ |
| `url` | `http` 的时候必填 ✓ |
| `behavior` | `classical` ✓ / `domain` ✓ / `ipcidr` ✓ |
| `format` | `yaml` ✓ / `text` ✓ / `mrs` ✓ |
| `interval` | 更新间隔（秒 ✓） |
| `path` | 可留空 ✓（留空时内核用 url 的 MD5 当文件名 ✓，文件放在内核的数据目录里 ✓） |
| `payload` | 只有 `inline` 用 ✓（每行一条规则 ✓） |

### 数据库

`routing_rules` ✓ 多两列 ✓：

- `rule_set` ✓：规则集的设置 ✓（JSON ✓，和策略分组的 `params` 一样 ✓）。
- `src` ✓：附加参数里的「匹配来源 IP」✓。

`no_resolve` ✓ 上一轮已经加过了 ✓。

### 运行时配置

程序写的部分 ✓（`GENERATED` ✓）多一个 `rule-providers` ✓：

```yaml
rule-providers:
  hk-media:
    type: http
    behavior: classical
    format: text
    interval: 86400
    url: https://ruleset.skk.moe/Clash/non_ip/stream_hk.txt
```

名字 ✓ 是规则的匹配内容 ✓。两条规则用同一个名字 ✓ → 只写一份 ✓。

## 二、附加参数

mihomo 的规则 ✓（<https://wiki.metacubex.one/config/rules/> ✓）后面可以带参数 ✓：

- `no-resolve` ✓：不把域名解析成地址再匹配 ✓。
- `src` ✓：把「目标 IP」的匹配变成「来源 IP」的匹配 ✓。

**只有关于目标 IP 的规则** ✓ 才有这两个参数 ✓（内核的规矩 ✓）：

| 规则 | 有附加参数 |
|---|---|
| IP 网段（`IP-CIDR`） | ✓ |
| IP 后缀（`IP-SUFFIX`） | ✓ |
| IP 所属 ASN（`IP-ASN`） | ✓ |
| 国家代码（`GEOIP`） | ✓ |
| 规则集（`RULE-SET`） | ✓ |
| 域名、端口、进程…… | ✗ |

内核把 `src` ✓ 和 `no-resolve` ✓ 一起打开 ✓（`src` 自己就带着它 ✓）✓。

编辑器里 ✓ 多一组「附加参数」✓：两个开关 ✓（不解析域名 ✓、匹配来源 IP ✓）。

写进内核时 ✓，那一行后面多 `,no-resolve` ✓ 和 `,src` ✓。

## 三、图标集没出来

### 原因

图标集 ✓ 有两个来源 ✓：跟着程序一起装的那份 ✓（`src/config/icons/` ✓），
和上次「更新图标集」存下来的那份 ✓（`icons.json` ✓）。

程序启动时 ✓ 用的是**存下来的那份** ✓ → 它是加 Qure 之前存的 ✓ → 里面没有 Qure 的图标 ✓
→ 所以看不见 ✓。

### 怎么改

存下来的那份 ✓ 和内置的那份 ✓ **合起来** ✓：

- 存下来的那份在前 ✓（用户更新过的 ✓ 排前面 ✓）。
- 内置的那份补上缺的 ✓（新加的图标包 ✓ 就这样进来了 ✓）。
- 同一个地址 ✓ 只留一份 ✓。

「更新图标集」✓ 还是把三份图标一起下下来 ✓ 存起来 ✓。

## 四、默认配置里的规则集

新的安装 ✓ 还是从 `src/config/default_policy.yaml` ✓ 拿默认的规则 ✓，
但规则集 ✓ 的设置 ✓ 也在那个文件里 ✓（`rule-providers` 那一段 ✓）✓ → 装规则的时候 ✓
按名字把设置装到规则上 ✓ ✓。

已经在用的机器 ✓：规则集的字段是空的 ✓ → 那条规则还是老的写法 ✓（没有规则集 ✓）✓，
运行时配置里也不写 `rule-providers` ✓ ✓。
