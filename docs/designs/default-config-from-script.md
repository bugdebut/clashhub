# 设计：默认配置改成脚本产出的那一份

## 改哪里

- `src/config/default.yaml`：值和新增的键（`dns.nameserver-policy`、`tun.route-exclude-address`
  已有元数据；`dns.fallback-filter` 只留 `geoip` / `geoip-code`）。
- `src/features/mihomo_config/fields.rs`：`dns.nameserver-policy` 的三条、`sniffer` 的十个路径
  都要加 `FieldMeta`（中文名、说明、平台范围），否则「每个选项都有名字」的测试会红。
- `src/config/default_policy.yaml`：`GEOSITE,private,直连` 后面加 `GEOIP,private,直连,no-resolve`。
- `src/config/default.yaml` 的 `application` 段：`system-proxy-address` 改成 `127.0.0.1:7894`。

## 配置页怎么看到新键

`build_groups` 把顶层映射一层层展开成字段：

- `dns.nameserver-policy` 是一个映射 → 展开成一个名为 `nameserver-policy` 的分组，三条键各是一个字段
  （路径 `dns.nameserver-policy.<键>`；键里没有点，按 `.` 分段的读写不受影响）。
- 值是字符串的显示成输入框，是列表的显示成文本框（每行一个）。
- `sniffer` 落在「全局配置」里，分组名就是键名（`sniffer`、`TLS`、`HTTP`、`QUIC`）。
- `sniffer.sniff.HTTP.ports` 整列写成字符串（`"80"`、`"8080-8880"`）：列表按「第一个元素是不是数字」
  决定保存时怎么解析，混着区间会被判成数字列表，一保存就报「包含无效数字」。整列是字符串时按文本
  保存，内核两种写法都接受（本机 `mihomo -t` 验证过）。
- 用户改这些字段时，稀疏覆盖写进 `settings.yaml`；运行时配置照旧由程序合并。

## 不变的边界

- 程序仍然不写 `external-controller`，仍然自己生成 `proxy-server-nameserver` 与
  `proxy-server-nameserver-policy`、订阅的 provider、策略组和规则。
- 出口分组仍来自数据库（内置 33 个正则分组），脚本里按节点名现场生成的地区组不进默认配置。
- 系统代理与 TUN 之间没有互斥。

## 测试策略

- 新增：默认值的断言（`mixed-port`、`dns.enable`、`nameserver-policy`、`tun.enable`、
  `geo-auto-update`、`geox-url.asn`、`sniffer` 整段）。
- 既有：`every_option_of_the_default_configuration_has_a_name`、
  `the_default_policy_is_a_configuration_of_the_policy_management`（规则条数）、
  跑真内核的 `the_core_accepts_the_defaults` / `the_core_accepts_every_kind_the_page_offers`。
