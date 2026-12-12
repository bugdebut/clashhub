//! The names, explanations and platform scopes of the mihomo options.
//!
//! The structure of the configuration and the defaults live in `src/config/default.yaml`; this
//! table says what each option is called, what it does and on which platform the kernel reads it.
//!
//! The platform scopes come from the kernel sources (`Meta/config/config.go`,
//! `Meta/listener/config/tun.go`) and from the documentation
//! (`wiki.metacubex.one/config/general/`, `wiki.metacubex.one/config/inbound/tun/`).

/// A platform the kernel runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Platform {
    Linux,
    MacOS,
    Android,
    Windows,
}

impl Platform {
    /// The name of the platform, as it is written in the documentation.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linux => "Linux",
            Self::MacOS => "macOS",
            Self::Android => "Android",
            Self::Windows => "Windows",
        }
    }

    /// The platform the program runs on.
    ///
    /// `None` is a platform the kernel has no options of its own for.
    pub const fn current() -> Option<Self> {
        if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else if cfg!(target_os = "macos") {
            Some(Self::MacOS)
        } else if cfg!(target_os = "android") {
            Some(Self::Android)
        } else if cfg!(target_os = "windows") {
            Some(Self::Windows)
        } else {
            None
        }
    }
}

/// The only platform that reads the option.
pub const LINUX: &[Platform] = &[Platform::Linux];
/// The only platform that reads the option.
pub const MACOS: &[Platform] = &[Platform::MacOS];
/// The only platform that reads the option.
pub const ANDROID: &[Platform] = &[Platform::Android];
/// The only platform that reads the option.
pub const WINDOWS: &[Platform] = &[Platform::Windows];
/// The platforms that are Unix: the socket of the controller works on them.
pub const UNIX: &[Platform] = &[Platform::Linux, Platform::MacOS, Platform::Android];

/// Where an option works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformScope {
    /// Every platform reads the option.
    Any,
    /// Only these platforms read the option.
    Only(&'static [Platform]),
    /// This platform ignores the option, the kernel forces another value there.
    Except(Platform),
}

impl PlatformScope {
    /// The platforms the option belongs to, when it belongs to some.
    pub const fn platforms(self) -> Option<&'static [Platform]> {
        match self {
            Self::Only(platforms) => Some(platforms),
            _ => None,
        }
    }

    /// Whether the kernel reads the option on `platform`.
    ///
    /// `None` is a platform the kernel has no options of its own for: an option of some
    /// platforms is not read there, and an option that is ignored somewhere else still is.
    pub fn applies_on(self, platform: Option<Platform>) -> bool {
        match self {
            Self::Any => true,
            Self::Only(platforms) => platform.is_some_and(|platform| platforms.contains(&platform)),
            Self::Except(except) => platform != Some(except),
        }
    }
}

/// What the page shows for one option.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMeta {
    /// The Chinese name of the option.
    pub title: &'static str,
    /// What the option does.
    pub description: &'static str,
    /// The platforms the kernel reads the option on.
    pub scope: PlatformScope,
}

/// The metadata of a mihomo option, looked up by its path in the configuration.
///
/// `None` means the option is not known here: the page then falls back to the key of the option as
/// its name. A test makes sure that every option of the default configuration is known.
pub fn meta_for(path: &str) -> Option<FieldMeta> {
    Some(match path {
        // ---------------------------------------------------------- 全局配置
        "mixed-port" => FieldMeta {
            title: "本机代理端口",
            description: "HTTP 和 SOCKS 都监听这个端口；出口检测用它来问各个站点看到的是哪个出口地址",
            scope: PlatformScope::Any,
        },
        "allow-lan" => FieldMeta {
            title: "允许局域网",
            description: "允许其他设备经过这个端口访问互联网",
            scope: PlatformScope::Any,
        },
        "bind-address" => FieldMeta {
            title: "绑定地址",
            description: "只允许通过这个地址接入；`*` 是所有地址",
            scope: PlatformScope::Any,
        },
        "lan-allowed-ips" => FieldMeta {
            title: "允许的 IP 段",
            description: "只对 allow-lan 生效，默认允许全部",
            scope: PlatformScope::Any,
        },
        "lan-disallowed-ips" => FieldMeta {
            title: "禁止的 IP 段",
            description: "黑名单优先于白名单",
            scope: PlatformScope::Any,
        },
        "authentication" => FieldMeta {
            title: "用户验证",
            description: "HTTP、SOCKS 和 mixed 端口的用户名和密码",
            scope: PlatformScope::Any,
        },
        "skip-auth-prefixes" => FieldMeta {
            title: "跳过验证的 IP 段",
            description: "这些地址不用用户名和密码",
            scope: PlatformScope::Any,
        },
        "mode" => FieldMeta {
            title: "运行模式",
            description: "rule 是规则匹配，global 是全局代理，direct 是全局直连",
            scope: PlatformScope::Any,
        },
        "log-level" => FieldMeta {
            title: "日志级别",
            description: "内核输出日志的等级，只在控制台和控制页面输出",
            scope: PlatformScope::Any,
        },
        "ipv6" => FieldMeta {
            title: "允许 IPv6",
            description: "内核是否接受 IPv6 流量",
            scope: PlatformScope::Any,
        },
        "keep-alive-interval" => FieldMeta {
            title: "Keep Alive 间隔",
            description: "TCP Keep Alive 包的间隔，单位是秒；调小能省移动设备的电",
            scope: PlatformScope::Any,
        },
        "keep-alive-idle" => FieldMeta {
            title: "Keep Alive 空闲时间",
            description: "TCP Keep Alive 的最大空闲时间，单位是秒",
            scope: PlatformScope::Any,
        },
        "disable-keep-alive" => FieldMeta {
            title: "禁用 Keep Alive",
            description: "关掉 TCP Keep Alive；Android 上内核强制为 true",
            scope: PlatformScope::Except(Platform::Android),
        },
        "find-process-mode" => FieldMeta {
            title: "进程匹配模式",
            description: "always 强制匹配所有进程，strict 由内核判断，off 不匹配进程（路由器上推荐）",
            scope: PlatformScope::Any,
        },
        "external-controller" => FieldMeta {
            title: "外部控制器地址",
            description: "内核的 RESTful 接口听的网络地址；留空不开这个端口，程序自己走本地套接字",
            scope: PlatformScope::Any,
        },
        "external-controller-cors.allow-origins" => FieldMeta {
            title: "允许的来源",
            description: "API 的 CORS 白名单，`*` 是所有来源",
            scope: PlatformScope::Any,
        },
        "external-controller-cors.allow-private-network" => FieldMeta {
            title: "允许访问局域网",
            description: "API 的 CORS 是否允许访问局域网的地址",
            scope: PlatformScope::Any,
        },
        "external-controller-tls" => FieldMeta {
            title: "外部控制器 HTTPS",
            description: "需要配上 tls 里的证书和私钥；用 TLS 也必须填 external-controller",
            scope: PlatformScope::Any,
        },
        "external-controller-routing-mark" => FieldMeta {
            title: "控制器的路由标记",
            description: "给 API 的监听 socket 设流量标记",
            scope: PlatformScope::Only(LINUX),
        },
        "external-doh-server" => FieldMeta {
            title: "API 上的 DoH",
            description: "在 RESTful API 端口上开一个 DoH 服务器；这个地址不校验 secret",
            scope: PlatformScope::Any,
        },
        "secret" => FieldMeta {
            title: "API 密钥",
            description: "访问 API 需要的密钥",
            scope: PlatformScope::Any,
        },
        "external-ui" => FieldMeta {
            title: "外部界面目录",
            description: "把静态网页资源放在 API 的 /ui 下；不在内核工作目录时要手动加进 SAFE_PATHS",
            scope: PlatformScope::Any,
        },
        "external-ui-name" => FieldMeta {
            title: "外部界面名字",
            description: "合并成 external-ui/<名字>；不填就更新 external-ui 目录",
            scope: PlatformScope::Any,
        },
        "external-ui-url" => FieldMeta {
            title: "外部界面下载地址",
            description: "更新外部界面时用的压缩包地址",
            scope: PlatformScope::Any,
        },
        "profile.store-selected" => FieldMeta {
            title: "记住策略组选择",
            description: "把每个策略组选中的成员存下来，下次启动还是它",
            scope: PlatformScope::Any,
        },
        "profile.store-fake-ip" => FieldMeta {
            title: "记住 Fake IP 映射",
            description: "同一个域名再次连接时还是给同一个假地址",
            scope: PlatformScope::Any,
        },
        "unified-delay" => FieldMeta {
            title: "统一延迟",
            description: "算 RTT，消掉连接握手带来的不同类型节点的延迟差异",
            scope: PlatformScope::Any,
        },
        "tcp-concurrent" => FieldMeta {
            title: "TCP 并发",
            description: "用 DNS 解析出的所有 IP 地址并发连接，用第一个成功的",
            scope: PlatformScope::Any,
        },
        "interface-name" => FieldMeta {
            title: "出口网卡",
            description: "留空由内核按系统路由自动挑；写成本机没有 IP 地址的网卡会让内核连不上任何节点（测速返回 503）",
            scope: PlatformScope::Any,
        },
        "routing-mark" => FieldMeta {
            title: "出站路由标记",
            description: "给 Linux 下的出站连接打流量标记",
            scope: PlatformScope::Only(LINUX),
        },
        "tls.certificate" => FieldMeta {
            title: "证书",
            description: "PEM 内容或文件路径；本地文件会热重载",
            scope: PlatformScope::Any,
        },
        "tls.private-key" => FieldMeta {
            title: "私钥",
            description: "证书对应的私钥，PEM 内容或文件路径；本地文件会热重载",
            scope: PlatformScope::Any,
        },
        "tls.ech-key" => FieldMeta {
            title: "ECH 密钥",
            description: "填了就启用 ECH",
            scope: PlatformScope::Any,
        },
        "geodata-mode" => FieldMeta {
            title: "GEOIP 用 dat",
            description: "true 用 geoip.dat，false 用 mmdb",
            scope: PlatformScope::Any,
        },
        "geodata-loader" => FieldMeta {
            title: "GEO 文件加载模式",
            description: "standard 是标准加载器，memconservative 是省内存的加载器",
            scope: PlatformScope::Any,
        },
        "geo-auto-update" => FieldMeta {
            title: "自动更新 GEO",
            description: "定时更新 geoip、geosite、mmdb 和 asn",
            scope: PlatformScope::Any,
        },
        "geo-update-interval" => FieldMeta {
            title: "GEO 更新间隔",
            description: "两次更新之间的间隔，单位是小时",
            scope: PlatformScope::Any,
        },
        "geox-url.geoip" => FieldMeta {
            title: "geoip 下载地址",
            description: "geoip.dat 的下载地址",
            scope: PlatformScope::Any,
        },
        "geox-url.geosite" => FieldMeta {
            title: "geosite 下载地址",
            description: "geosite.dat 的下载地址",
            scope: PlatformScope::Any,
        },
        "geox-url.mmdb" => FieldMeta {
            title: "mmdb 下载地址",
            description: "国家代码库（mmdb）的下载地址",
            scope: PlatformScope::Any,
        },
        "geox-url.asn" => FieldMeta {
            title: "ASN 下载地址",
            description: "自治系统号库（ASN）的下载地址",
            scope: PlatformScope::Any,
        },
        "global-ua" => FieldMeta {
            title: "全局 UA",
            description: "下载外部资源时用的 User-Agent",
            scope: PlatformScope::Any,
        },
        "etag-support" => FieldMeta {
            title: "ETag 支持",
            description: "下载外部资源时用 ETag，省流量",
            scope: PlatformScope::Any,
        },

        // ---------------------------------------------------------- DNS 配置
        "dns.enable" => FieldMeta {
            title: "启用 DNS",
            description: "内核自带的 DNS 服务",
            scope: PlatformScope::Any,
        },
        "dns.cache-algorithm" => FieldMeta {
            title: "缓存算法",
            description: "lru 是最近最少使用，arc 是自适应",
            scope: PlatformScope::Any,
        },
        "dns.prefer-h3" => FieldMeta {
            title: "优先 H3",
            description: "用 HTTP/3 去问 DNS 服务器",
            scope: PlatformScope::Any,
        },
        "dns.use-hosts" => FieldMeta {
            title: "使用 hosts",
            description: "用配置里的 hosts 段",
            scope: PlatformScope::Any,
        },
        "dns.use-system-hosts" => FieldMeta {
            title: "使用系统 hosts",
            description: "读系统的 hosts 文件",
            scope: PlatformScope::Any,
        },
        "dns.respect-rules" => FieldMeta {
            title: "遵守路由规则",
            description: "DNS 的查询也走规则匹配",
            scope: PlatformScope::Any,
        },
        "dns.listen" => FieldMeta {
            title: "DNS 监听地址",
            description: "0.0.0.0 会把 DNS 开放给局域网，allow-lan 管不到它",
            scope: PlatformScope::Any,
        },
        "dns.ipv6" => FieldMeta {
            title: "DNS 用 IPv6",
            description: "用 IPv6 去问 DNS 服务器",
            scope: PlatformScope::Any,
        },
        "dns.default-nameserver" => FieldMeta {
            title: "默认 DNS",
            description: "给 nameserver 里的域名解析用的服务器，必须写 IP 地址",
            scope: PlatformScope::Any,
        },
        "dns.enhanced-mode" => FieldMeta {
            title: "解析模式",
            description: "fake-ip 给每个域名一个假地址，redir-host 用真实地址",
            scope: PlatformScope::Any,
        },
        "dns.fake-ip-range" => FieldMeta {
            title: "Fake IP 网段",
            description: "假地址的网段",
            scope: PlatformScope::Any,
        },
        "dns.fake-ip-range6" => FieldMeta {
            title: "Fake IP6 网段",
            description: "IPv6 的假地址网段",
            scope: PlatformScope::Any,
        },
        "dns.fake-ip-filter-mode" => FieldMeta {
            title: "Fake IP 过滤模式",
            description: "blacklist 是这些域名不走假地址，whitelist 是只有这些域名走假地址",
            scope: PlatformScope::Any,
        },
        "dns.fake-ip-filter" => FieldMeta {
            title: "Fake IP 过滤名单",
            description: "这些域名不走假地址",
            scope: PlatformScope::Any,
        },
        "dns.fake-ip-ttl" => FieldMeta {
            title: "Fake IP 有效期",
            description: "假地址多久回收，单位是秒",
            scope: PlatformScope::Any,
        },
        "dns.nameserver" => FieldMeta {
            title: "域名服务器",
            description: "问域名的服务器",
            scope: PlatformScope::Any,
        },
        "dns.fallback" => FieldMeta {
            title: "备用服务器",
            description: "命中 fallback-filter 的域名问这些服务器",
            scope: PlatformScope::Any,
        },
        "dns.proxy-server-nameserver" => FieldMeta {
            title: "节点域名服务器",
            description: "解析节点服务器域名用的服务器",
            scope: PlatformScope::Any,
        },
        "dns.direct-nameserver" => FieldMeta {
            title: "直连域名服务器",
            description: "DIRECT 问域名的服务器",
            scope: PlatformScope::Any,
        },
        "dns.direct-nameserver-follow-policy" => FieldMeta {
            title: "直连跟随策略",
            description: "直连的查询也走 nameserver-policy",
            scope: PlatformScope::Any,
        },
        "dns.fallback-filter.geoip" => FieldMeta {
            title: "备用过滤用 GeoIP",
            description: "命中这些国家代码的域名问 fallback",
            scope: PlatformScope::Any,
        },
        "dns.fallback-filter.geoip-code" => FieldMeta {
            title: "备用过滤的国家代码",
            description: "国家代码列表",
            scope: PlatformScope::Any,
        },
        "dns.fallback-filter.geosite" => FieldMeta {
            title: "备用过滤用 GeoSite",
            description: "命中这些域名集合的问 fallback",
            scope: PlatformScope::Any,
        },
        "dns.fallback-filter.ipcidr" => FieldMeta {
            title: "备用过滤用 IP 段",
            description: "命中这些 IP 段的问 fallback",
            scope: PlatformScope::Any,
        },
        "dns.fallback-filter.domain" => FieldMeta {
            title: "备用过滤用域名",
            description: "命中这些域名的问 fallback",
            scope: PlatformScope::Any,
        },
        "dns.nameserver-policy.geosite:private" => FieldMeta {
            title: "私有地址用系统 DNS",
            description: "nameserver-policy 的一条：geosite:private 里的域名用系统自带的 DNS 解析",
            scope: PlatformScope::Any,
        },
        "dns.nameserver-policy.geosite:tld-cn,cn,steam@cn,category-games@cn,microsoft@cn,apple@cn,category-game-platforms-download@cn,category-public-tracker" => FieldMeta {
            title: "国内域名用国内 DNS",
            description: "nameserver-policy 的一条：这些集合里的域名问国内的 DoH",
            scope: PlatformScope::Any,
        },
        "dns.nameserver-policy.geosite:jetbrains-ai,category-ai-!cn,category-ai-chat-!cn,gfw" => FieldMeta {
            title: "AI 与被墙域名用国外 DNS",
            description: "nameserver-policy 的一条：这些集合里的域名问国外的 DoH",
            scope: PlatformScope::Any,
        },
        "dns.fallback-lazy-query" => FieldMeta {
            title: "备用延迟查询",
            description: "命中过滤时才去问 fallback，平时不占着连接",
            scope: PlatformScope::Any,
        },

        // ---------------------------------------------------------- TUN 配置
        "tun.enable" => FieldMeta {
            title: "启用 TUN",
            description: "接管系统流量，需要管理员权限",
            scope: PlatformScope::Any,
        },
        "tun.stack" => FieldMeta {
            title: "协议栈",
            description: "mips 是 mihomo 自己的栈，system 用系统栈，gvisor 在用户态实现，mixed 是 tcp 用 system、udp 用 gvisor",
            scope: PlatformScope::Any,
        },
        "tun.auto-route" => FieldMeta {
            title: "自动路由",
            description: "把全局流量路由进 TUN 网卡",
            scope: PlatformScope::Any,
        },
        "tun.auto-redirect" => FieldMeta {
            title: "自动重定向",
            description: "用 iptables 或 nftables 重定向 TCP 连接，需要 auto-route 已开启",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.auto-detect-interface" => FieldMeta {
            title: "自动检测出口网卡",
            description: "多出口网卡的机器建议手动指定出口网卡",
            scope: PlatformScope::Any,
        },
        "tun.dns-mode" => FieldMeta {
            title: "系统 DNS 方式",
            description: "disabled 不动系统 DNS，native 把 TUN 地址设成系统 DNS，hijack 再额外劫持 53 端口（Windows 需要 strict-route，Linux 需要 auto-redirect）",
            scope: PlatformScope::Any,
        },
        "tun.dns-hijack" => FieldMeta {
            title: "DNS 劫持",
            description: "把匹配到的 DNS 连接交给内核的 DNS；macOS 和 Windows 劫持不到局域网的 DNS",
            scope: PlatformScope::Any,
        },
        "tun.device" => FieldMeta {
            title: "TUN 网卡名",
            description: "macOS 上只能用 utun 开头的名字；程序会自己挑一个没有被占用的",
            scope: PlatformScope::Any,
        },
        "tun.mtu" => FieldMeta {
            title: "MTU",
            description: "最大传输单元，会影响极限状态下的速率，一般默认就行",
            scope: PlatformScope::Any,
        },
        "tun.strict-route" => FieldMeta {
            title: "严格路由",
            description: "Linux 上防止地址泄漏，Windows 上防止 DNS 泄漏",
            scope: PlatformScope::Except(Platform::MacOS),
        },
        "tun.gso" => FieldMeta {
            title: "GSO 分段卸载",
            description: "启用通用分段卸载",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.gso-max-size" => FieldMeta {
            title: "GSO 数据块上限",
            description: "分段卸载的数据块最大长度，单位是字节",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.recvmsgx" => FieldMeta {
            title: "Darwin 读包方式",
            description: "Darwin 上用 recvmsg 读数据，绕开 UDP 的 GRO",
            scope: PlatformScope::Only(MACOS),
        },
        "tun.sendmsgx" => FieldMeta {
            title: "Darwin 发包方式",
            description: "Darwin 上用 sendmsg 发数据；内核默认关着，打开可能在多线程下载时卡住内核",
            scope: PlatformScope::Only(MACOS),
        },
        "tun.inet6-address" => FieldMeta {
            title: "IPv6 地址",
            description: "TUN 网卡的 IPv6 地址，需要顶层的 ipv6 为 true",
            scope: PlatformScope::Any,
        },
        "tun.udp-timeout" => FieldMeta {
            title: "UDP 超时",
            description: "UDP NAT 的过期时间，单位是秒",
            scope: PlatformScope::Any,
        },
        "tun.iproute2-table-index" => FieldMeta {
            title: "iproute2 路由表索引",
            description: "auto-route 生成的 iproute2 路由表索引",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.iproute2-rule-index" => FieldMeta {
            title: "iproute2 规则索引",
            description: "auto-route 生成的 iproute2 规则起始索引",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.endpoint-independent-nat" => FieldMeta {
            title: "独立端点 NAT",
            description: "打开会略微掉性能，不需要就别开",
            scope: PlatformScope::Any,
        },
        "tun.congestion-controller" => FieldMeta {
            title: "拥塞控制算法",
            description: "cubic、reno、bbr 或 bbr3，只在 mips 协议栈下生效",
            scope: PlatformScope::Any,
        },
        "tun.route-address-set" => FieldMeta {
            title: "路由规则集",
            description: "把这些规则集里的网段加进防火墙，不匹配的流量绕过路由；需要 nftables、auto-route 和 auto-redirect",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.route-exclude-address-set" => FieldMeta {
            title: "排除路由规则集",
            description: "把这些规则集里的网段从路由里排除；需要 nftables、auto-route 和 auto-redirect",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.route-address" => FieldMeta {
            title: "路由网段",
            description: "auto-route 时路由这些网段而不是默认路由，一般无需配置",
            scope: PlatformScope::Any,
        },
        "tun.route-exclude-address" => FieldMeta {
            title: "排除路由网段",
            description: "auto-route 时排除这些网段",
            scope: PlatformScope::Any,
        },
        "tun.include-interface" => FieldMeta {
            title: "只走这些网卡",
            description: "和 exclude-interface 冲突，不能一起填；一个都不填就是不做这个过滤",
            scope: PlatformScope::Any,
        },
        "tun.exclude-interface" => FieldMeta {
            title: "不走这些网卡",
            description: "和 include-interface 冲突，不能一起填；一个都不填就是不做这个过滤",
            scope: PlatformScope::Any,
        },
        "tun.include-uid" => FieldMeta {
            title: "包含的用户",
            description: "这些用户的流量走 TUN；UID 规则只在 Linux 下被支持，并且需要 auto-route",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.include-uid-range" => FieldMeta {
            title: "包含的用户范围",
            description: "这些范围的用户的流量走 TUN；只在 Linux 下被支持",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.exclude-uid" => FieldMeta {
            title: "排除的用户",
            description: "这些用户的流量不走 TUN；只在 Linux 下被支持",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.exclude-uid-range" => FieldMeta {
            title: "排除的用户范围",
            description: "只在 Linux 下被支持",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.include-mac-address" => FieldMeta {
            title: "包含的 MAC 地址",
            description: "按来源 MAC 限制被路由的局域网设备；只在 Linux 下被支持，并且需要 auto-route 和 auto-redirect",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.exclude-mac-address" => FieldMeta {
            title: "排除的 MAC 地址",
            description: "按来源 MAC 排除局域网设备的流量；只在 Linux 下被支持，并且需要 auto-route 和 auto-redirect",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.include-android-user" => FieldMeta {
            title: "包含的 Android 用户",
            description: "Android 的用户和应用规则只在 Android 下被支持，并且需要 auto-route",
            scope: PlatformScope::Only(ANDROID),
        },
        "tun.include-package" => FieldMeta {
            title: "包含的应用包名",
            description: "这些应用的流量走 TUN；只在 Android 下被支持",
            scope: PlatformScope::Only(ANDROID),
        },
        "tun.exclude-package" => FieldMeta {
            title: "排除的应用包名",
            description: "这些应用的流量不走 TUN；只在 Android 下被支持",
            scope: PlatformScope::Only(ANDROID),
        },

        // ---------------------------------------------------------- 嗅探配置
        "sniffer.enable" => FieldMeta {
            title: "启用嗅探",
            description: "从流量里猜出域名（TLS 的 SNI、HTTP 的 Host、QUIC 的 SNI），不用等 DNS 就能按域名分流",
            scope: PlatformScope::Any,
        },
        "sniffer.parse-pure-ip" => FieldMeta {
            title: "嗅探纯 IP",
            description: "目的地址是纯 IP 的连接也去嗅探域名",
            scope: PlatformScope::Any,
        },
        "sniffer.force-dns-mapping" => FieldMeta {
            title: "强制 DNS 映射",
            description: "用 DNS 解析的结果补上没嗅探出域名的流量（redir-host 模式下用）",
            scope: PlatformScope::Any,
        },
        "sniffer.override-destination" => FieldMeta {
            title: "覆盖目标地址",
            description: "用嗅探到的域名替换连接的目标地址",
            scope: PlatformScope::Any,
        },
        "sniffer.sniff.TLS.ports" => FieldMeta {
            title: "TLS 端口",
            description: "在这些端口上嗅探 TLS 的 SNI",
            scope: PlatformScope::Any,
        },
        "sniffer.sniff.HTTP.ports" => FieldMeta {
            title: "HTTP 端口",
            description: "在这些端口上嗅探 HTTP 的 Host；可以写区间，如 8080-8880",
            scope: PlatformScope::Any,
        },
        "sniffer.sniff.QUIC.ports" => FieldMeta {
            title: "QUIC 端口",
            description: "在这些端口上嗅探 QUIC 的 SNI",
            scope: PlatformScope::Any,
        },
        "sniffer.skip-dst-address" => FieldMeta {
            title: "不嗅探的目标地址",
            description: "目的地址在这些网段里的连接不嗅探",
            scope: PlatformScope::Any,
        },
        "sniffer.skip-src-address" => FieldMeta {
            title: "不嗅探的来源地址",
            description: "来源地址在这些网段里的连接不嗅探",
            scope: PlatformScope::Any,
        },
        "sniffer.skip-domain" => FieldMeta {
            title: "不嗅探的域名",
            description: "这些域名不嗅探，支持 `+.` 这种通配",
            scope: PlatformScope::Any,
        },
        // ---------------------------------------------------------- NTP 配置
        "ntp.enable" => FieldMeta {
            title: "启用 NTP",
            description: "用 NTP 对时",
            scope: PlatformScope::Any,
        },
        "ntp.write-to-system" => FieldMeta {
            title: "写入系统时间",
            description: "把对时结果写进系统时钟",
            scope: PlatformScope::Any,
        },
        "ntp.server" => FieldMeta {
            title: "NTP 服务器",
            description: "对时用的服务器",
            scope: PlatformScope::Any,
        },
        "ntp.port" => FieldMeta {
            title: "NTP 端口",
            description: "对时用的端口",
            scope: PlatformScope::Any,
        },
        "ntp.interval" => FieldMeta {
            title: "对时间隔",
            description: "多久对一次时，单位是秒",
            scope: PlatformScope::Any,
        },
        "ntp.dialer-proxy" => FieldMeta {
            title: "对时代理",
            description: "用哪个代理去连 NTP 服务器",
            scope: PlatformScope::Any,
        },


        // ---------------------------------------------------------- 补全的配置项
        "port" => FieldMeta {
            title: "HTTP 代理端口",
            description: "只开 HTTP 代理的端口；0 是不开",
            scope: PlatformScope::Any,
        },
        "socks-port" => FieldMeta {
            title: "SOCKS5 代理端口",
            description: "只开 SOCKS5 代理的端口；0 是不开",
            scope: PlatformScope::Any,
        },
        "redir-port" => FieldMeta {
            title: "透明代理端口",
            description: "Linux 的 REDIRECT 和 macOS 的 pf 用的端口；0 是不开",
            scope: PlatformScope::Any,
        },
        "tproxy-port" => FieldMeta {
            title: "TPROXY 端口",
            description: "Linux 的 TPROXY 用的端口；0 是不开",
            scope: PlatformScope::Only(LINUX),
        },
        "ss-config" => FieldMeta {
            title: "Shadowsocks 服务端配置",
            description: "Shadowsocks 服务端的配置文件；留空不开",
            scope: PlatformScope::Any,
        },
        "vmess-config" => FieldMeta {
            title: "VMess 服务端配置",
            description: "VMess 服务端的配置文件；留空不开",
            scope: PlatformScope::Any,
        },
        "inbound-tfo" => FieldMeta {
            title: "入站 TCP Fast Open",
            description: "入站连接开 TCP Fast Open",
            scope: PlatformScope::Any,
        },
        "inbound-mptcp" => FieldMeta {
            title: "入站 MPTCP",
            description: "入站连接开 MPTCP",
            scope: PlatformScope::Any,
        },
        "external-controller-pipe" => FieldMeta {
            title: "外部控制器管道",
            description: "外部控制器的命名管道；程序自管：由程序写入运行时配置，不能改",
            scope: PlatformScope::Only(WINDOWS),
        },
        "external-controller-unix" => FieldMeta {
            title: "外部控制器套接字",
            description: "外部控制器的 Unix 套接字；程序自管：由程序写入运行时配置，不能改",
            scope: PlatformScope::Only(UNIX),
        },
        "geosite-matcher" => FieldMeta {
            title: "geosite 匹配器",
            description: "规则集里 geosite 的匹配器；留空用内核默认的",
            scope: PlatformScope::Any,
        },
        "dns.ipv6-timeout" => FieldMeta {
            title: "IPv6 超时",
            description: "等 IPv6 的 DNS 结果多久，单位是毫秒",
            scope: PlatformScope::Any,
        },
        "dns.listen-routing-mark" => FieldMeta {
            title: "DNS 路由标记",
            description: "DNS 监听端口的路由标记；0 是不设",
            scope: PlatformScope::Any,
        },
        "dns.cache-max-size" => FieldMeta {
            title: "缓存上限",
            description: "DNS 缓存最多存多少条；0 是内核默认",
            scope: PlatformScope::Any,
        },
        "tun.auto-redirect-input-mark" => FieldMeta {
            title: "自动重定向的输入标记",
            description: "自动重定向的输入标记；0 是内核默认",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.auto-redirect-output-mark" => FieldMeta {
            title: "自动重定向的输出标记",
            description: "自动重定向的输出标记；0 是内核默认",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.auto-redirect-iproute2-fallback-rule-index" => FieldMeta {
            title: "兜底规则序号",
            description: "自动重定向的 iproute2 兜底规则序号；0 是内核默认",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.loopback-address" => FieldMeta {
            title: "回环地址",
            description: "TUN 设备用的回环地址",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.exclude-src-port" => FieldMeta {
            title: "排除的来源端口",
            description: "这些来源端口不走 TUN",
            scope: PlatformScope::Any,
        },
        "tun.exclude-src-port-range" => FieldMeta {
            title: "排除的来源端口区间",
            description: "这些来源端口区间不走 TUN，如 1000-2000",
            scope: PlatformScope::Any,
        },
        "tun.exclude-dst-port" => FieldMeta {
            title: "排除的目标端口",
            description: "这些目标端口不走 TUN",
            scope: PlatformScope::Any,
        },
        "tun.exclude-dst-port-range" => FieldMeta {
            title: "排除的目标端口区间",
            description: "这些目标端口区间不走 TUN，如 1000-2000",
            scope: PlatformScope::Any,
        },
        "tun.icmp-timeout" => FieldMeta {
            title: "ICMP 超时",
            description: "ICMP 的超时，单位是毫秒；0 是内核默认",
            scope: PlatformScope::Any,
        },
        "tun.disable-icmp-forwarding" => FieldMeta {
            title: "不转发 ICMP",
            description: "不转发 ICMP",
            scope: PlatformScope::Any,
        },
        "tun.file-descriptor" => FieldMeta {
            title: "文件描述符",
            description: "TUN 设备用的文件描述符；0 是内核自己开",
            scope: PlatformScope::Only(LINUX),
        },
        "tun.inet4-route-address" => FieldMeta {
            title: "IPv4 路由地址",
            description: "只给 IPv4 用的路由地址",
            scope: PlatformScope::Any,
        },
        "tun.inet6-route-address" => FieldMeta {
            title: "IPv6 路由地址",
            description: "只给 IPv6 用的路由地址",
            scope: PlatformScope::Any,
        },
        "tun.inet4-route-exclude-address" => FieldMeta {
            title: "IPv4 排除地址",
            description: "只给 IPv4 用的排除地址",
            scope: PlatformScope::Any,
        },
        "tun.inet6-route-exclude-address" => FieldMeta {
            title: "IPv6 排除地址",
            description: "只给 IPv6 用的排除地址",
            scope: PlatformScope::Any,
        },
        "tun.processors-per-channel" => FieldMeta {
            title: "每通道处理器数",
            description: "每个通道用几个处理器；1 省内存",
            scope: PlatformScope::Any,
        },
        "sniffer.sniffing" => FieldMeta {
            title: "嗅探的协议",
            description: "只嗅探这些协议（TLS、HTTP、QUIC）；留空按 sniff 里的端口",
            scope: PlatformScope::Any,
        },
        "sniffer.force-domain" => FieldMeta {
            title: "强制嗅探的域名",
            description: "这些域名强制嗅探",
            scope: PlatformScope::Any,
        },
        "tls.client-auth-type" => FieldMeta {
            title: "客户端证书校验方式",
            description: "校验客户端证书的方式；留空不校验",
            scope: PlatformScope::Any,
        },
        "tls.client-auth-cert" => FieldMeta {
            title: "校验用的证书",
            description: "校验客户端证书用的证书；留空用 tls.certificate",
            scope: PlatformScope::Any,
        },
        "tls.custom-certifactes" => FieldMeta {
            title: "额外的证书",
            description: "额外的证书（内核的字段名就是这个拼写）",
            scope: PlatformScope::Any,
        },
        "tuic-server.enable" => FieldMeta {
            title: "启用 TUIC 服务端",
            description: "在内核里开一个 TUIC 服务端",
            scope: PlatformScope::Any,
        },
        "tuic-server.listen" => FieldMeta {
            title: "监听地址",
            description: "TUIC 服务端监听的地址和端口；留空不开",
            scope: PlatformScope::Any,
        },
        "tuic-server.token" => FieldMeta {
            title: "令牌",
            description: "客户端连上来用的令牌",
            scope: PlatformScope::Any,
        },
        "tuic-server.certificate" => FieldMeta {
            title: "证书",
            description: "TLS 证书的路径",
            scope: PlatformScope::Any,
        },
        "tuic-server.private-key" => FieldMeta {
            title: "私钥",
            description: "TLS 私钥的路径",
            scope: PlatformScope::Any,
        },
        "tuic-server.congestion-controller" => FieldMeta {
            title: "拥塞控制",
            description: "拥塞控制算法；留空用内核默认的",
            scope: PlatformScope::Any,
        },
        "tuic-server.max-idle-time" => FieldMeta {
            title: "最大空闲时间",
            description: "连接空闲多久就断开，单位是毫秒",
            scope: PlatformScope::Any,
        },
        "tuic-server.authentication-timeout" => FieldMeta {
            title: "认证超时",
            description: "客户端多久没认证就断开，单位是毫秒",
            scope: PlatformScope::Any,
        },
        "tuic-server.alpn" => FieldMeta {
            title: "ALPN",
            description: "TLS 的 ALPN",
            scope: PlatformScope::Any,
        },
        "tuic-server.max-udp-relay-packet-size" => FieldMeta {
            title: "UDP 中继包上限",
            description: "UDP 中继包的最大长度",
            scope: PlatformScope::Any,
        },
        "tuic-server.cwnd" => FieldMeta {
            title: "初始拥塞窗口",
            description: "初始拥塞窗口；0 是内核默认",
            scope: PlatformScope::Any,
        },
        "iptables.enable" => FieldMeta {
            title: "启用 iptables 转发",
            description: "用 iptables 把流量转发到 TUN",
            scope: PlatformScope::Only(LINUX),
        },
        "iptables.inbound-interface" => FieldMeta {
            title: "入站网卡",
            description: "从哪个网卡进来的流量转发到 TUN",
            scope: PlatformScope::Only(LINUX),
        },
        "iptables.bypass" => FieldMeta {
            title: "绕过",
            description: "这些地址不转发",
            scope: PlatformScope::Only(LINUX),
        },
        "iptables.dns-redirect" => FieldMeta {
            title: "DNS 重定向",
            description: "把 53 端口的 DNS 请求转到内核",
            scope: PlatformScope::Only(LINUX),
        },
        "experimental.fingerprints" => FieldMeta {
            title: "指纹",
            description: "TLS 指纹的列表",
            scope: PlatformScope::Any,
        },
        "experimental.quic-go-disable-gso" => FieldMeta {
            title: "禁用 QUIC GSO",
            description: "关掉 QUIC 的 GSO",
            scope: PlatformScope::Any,
        },
        "experimental.quic-go-disable-ecn" => FieldMeta {
            title: "禁用 QUIC ECN",
            description: "关掉 QUIC 的 ECN；不支持 ECN 的网络会卡住",
            scope: PlatformScope::Any,
        },
        "experimental.dialer-ip4p-convert" => FieldMeta {
            title: "IP4P 转换",
            description: "拨号时把 IPv4 映射成 IPv6 的 IP4P 地址",
            scope: PlatformScope::Any,
        },
        "clash-for-android.append-system-dns" => FieldMeta {
            title: "追加系统 DNS",
            description: "把系统的 DNS 服务器追加到 DNS 列表",
            scope: PlatformScope::Only(ANDROID),
        },
        "clash-for-android.ui-subtitle-pattern" => FieldMeta {
            title: "副标题样式",
            description: "界面上副标题的写法",
            scope: PlatformScope::Only(ANDROID),
        },

        _ => return None,
    })
}
