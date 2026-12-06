# 默认配置改成脚本产出的那一份

## 规划

**目标**

把一份 mihomo「全局脚本」产出的配置结果作为 ClashHub 的默认 Mihomo 配置（`src/config/default.yaml`），
出口分组仍用软件内置的那 33 个正则分组。

**照搬什么**

- 全局：`mixed-port: 7894`、`log-level: warning`、`ipv6: false`、`routing-mark: 6666`、
  `external-controller-routing-mark: 5566`、`external-ui` 与 `external-ui-url`（zashboard）、
  `geo-auto-update: true`、以及 geo 下载地址（`geox-url`，ASN 用脚本里的地址）。
- DNS：整段按脚本——`enable: true`、`cache-algorithm: arc`、`listen: 127.0.0.1:1053`、
  `enhanced-mode: fake-ip`、`respect-rules: true`、`fake-ip-filter-mode: whitelist` 与它的
  geosite 名单、`direct-nameserver`、`fallback`（两个 DoH）、`fallback-filter`（只留 geoip），
  新增 `nameserver-policy`（三条，键是 geosite 集合）。
- TUN：除 `enable` 外的值按脚本——`stack: mixed`、`device: utun1999`、`auto-redirect: true`、
  `strict-route: true`、`mtu: 1500`、`gso: true`、`exclude-interface`、`route-exclude-address`。
- NTP：`enable: true`、`server: ntp.aliyun.com`。
- 嗅探（`sniffer`）：整段按脚本——`enable: true`、`parse-pure-ip`、`force-dns-mapping`、
  `override-destination: false`、TLS/HTTP/QUIC 的端口、两个跳过地址列表（脚本里的
  `bypassProxyCidrs`，16 条）和 `skip-domain`。
- 默认策略：补上脚本里有而默认策略没有的 `GEOIP,private,直连,no-resolve`。

**不照搬什么**

- 私密配置：`authentication`、`skip-auth-prefixes`、`secret`、`dns.proxy-server-nameserver`、
  `dns.proxy-server-nameserver-policy`（后两个由程序按订阅生成）。
- `external-controller`：程序只走本地套接字/管道（ADR 0036），写了内核会开网络端口。
- `port` / `socks-port` / `redir-port` / `tproxy-port`：不加，只改 `mixed-port`。
- `proxies`、`proxy-groups`、`rules`、`rule-providers`：程序自己生成（订阅进 provider，
  策略组来自 `default_policy.yaml`，出口分组来自数据库里的内置分组）。
- TUN 的 `enable`：保持 `false`（Windows 上没有提权服务，默认开内核起不来）。
- `sniffer` 里每个协议自己的 `override-destination`：脚本没有，不加。
- 系统代理默认地址跟着 `mixed-port` 改成 `127.0.0.1:7894`。

**验收标准**

1. `default.yaml` 的值与上面一致，新键都有中文名和说明（`every_option_of_the_default_configuration_has_a_name` 通过）。
2. 默认策略多一条 `GEOIP,private,直连,no-resolve`，其余规则不动。
3. 四道门禁通过；跑真内核的测试（`the_core_accepts_the_defaults` 等）仍通过。

**风险**

- `mixed-port` 改了以后，老用户 `settings.yaml` 里的覆盖不会跟着变；系统代理默认地址也只在没有覆盖时生效。
- `nameserver-policy` 和 `fake-ip-filter` 里的 `geosite:` 依赖 geosite.dat；离线时内核校验会失败。
- `geo-auto-update: true` 让内核自己更新 geo 文件；ASN 的地址在 GitHub 上，可能慢。
- `nameserver-policy` 的键带冒号、逗号和 `@`：配置页按路径（以 `.` 分段）读写，键里没有点，
  但要确认读写和运行时配置生成都没问题。

## 结果

1. `default.yaml` 的值与上面一致；`sniffer` 是后来补的（用户决定加）：新键都加了中文名和说明，
   `every_option_of_the_default_configuration_has_a_name` 通过。
2. `sniffer` 的默认值有单独一条测试（`the_sniffer_is_the_one_of_the_configuration_script`）。
3. 本机用 mihomo v1.19.34 `-t` 校验过：`ports` 里混着数字和区间（`80` 与 `8080-8880`）、
   以及整列写成字符串，两种都被内核接受。
4. 四道门禁通过；跑真内核的测试仍通过。
