# 设计：mihomo 配置页面的中文标题与平台特化项

## 元数据放在哪里

`src/config/default.yaml` 继续是配置的**结构与默认值**的来源（它决定页面上有哪些字段、哪些分组）；
选项的**名字、说明、平台范围、单位**放在新的 `src/features/mihomo_config/fields.rs` 里，用字段路径查。

为什么不做成 YAML 注释：注释只能是一句话，装不下「只在 Linux 生效」「单位是小时」这类结构化信息，
解析注释又要另写一个 YAML 词法扫描器。放在 Rust 侧是一张普通表，编译器保证路径写错时能查出来，
新增字段时忘了写标题会被测试挡住。

## 数据模型

```rust
/// 一个选项在哪些平台上生效。
pub enum PlatformScope {
    /// 哪个平台都生效。
    Any,
    /// 只有这个平台认这个选项。
    Only(Platform),
    /// 哪个平台都不认（内核在那个平台上强制另一个值）。
    Except(Platform),
}
```

`ConfigField` 增加：

- `title`：中文标题，页面上当标签用。
- `key`：YAML 键名，写在说明里，用户对着文件改时找得到。
- `scope`：平台范围。
- `unit`：数字选项的单位（秒、小时、字节……），写在说明里。

`ConfigGroup` 增加 `scope`，分组按范围拆开。

## 分组规则

一个映射（`tun`、`dns`、`tls`…）里的字段按 `scope` 分成几个组：

- `Any` 的字段留在原组，组名不变（`基础设置`）。
- `Only(p)` 的字段单独成组，组名是「仅 {平台}」，组名后面带上原组名（`TUN · 仅 Linux`），
  免得两个映射都有同平台的字段时看不出这个组是谁的。
- `Except(p)` 的字段留在原组，说明里写明「{平台} 上不生效」。

折叠：平台的组放在同一页的末尾，`SettingGroup` 本身没有折叠能力（页面里的分组都是展开的），
所以折叠靠**分组本身**实现——平台的字段不再和通用字段排在一起，而是集中成一组，用户一眼能看出
这一组不是自己这台机器用的。通用字段在前，平台分组在后。

**后续改动**（见 `docs/designs/hide-other-platform-settings.md`）：页面上不再显示非本平台的项——
「仅其它平台」的组与字段、以及「在本平台不生效」的字段都隐藏（`groups_for_platform`），
分组仍然照上面的规则构建，只是不再全部渲染。运行时配置与 `settings.yaml` 的写入不变。

## 页面渲染

- 标签：中文标题。
- 说明：说明文字 + YAML 键名 + 单位 + 依赖关系（例如「需要 auto-route」）。
- 数字选项：普通 `Input`，输入时只保留数字、`-`、`.`，写回配置时仍然是数字。

数字选项不用步进控件：加减号对「秒」「毫秒」「索引」这类取值没有意义，而且内核并不校验上限，
用户自己填比点几十次快。

## 平台标注的依据

标注来自两处，提交时都查过：

- 内核源码 `Meta/config/config.go`、`Meta/listener/config/tun.go`：字段名、结构体注释（`darwin
  special config`）、哪些键内核已经移除（`global-client-fingerprint`）。
- 文档 `wiki.metacubex.one/config/general/`、`wiki.metacubex.one/config/inbound/tun/`：每个选项
  写明的平台限制。

已经确认的：

| 选项 | 平台 | 依据 |
| --- | --- | --- |
| `routing-mark` | 仅 Linux | 文档「为 Linux 下的出站连接提供默认流量标记」 |
| `external-controller-routing-mark` | 仅 Linux | 文档「仅支持 Linux」 |
| `disable-keep-alive` | Android 强制 true | 文档「在 Android 强制为 true」 |
| `global-client-fingerprint` | 内核已移除 | `parseGeneral()` 里打 error 日志，文档标为已弃用 |
| `tun.auto-redirect` | 仅 Linux | 文档「仅支持 Linux」 |
| `tun.gso` | 仅 Linux | 文档「仅支持 Linux」 |
| `tun.iproute2-*` | 仅 Linux | `auto-route` 生成的 iproute2 索引 |
| `tun.route-*-address-set` | 仅 Linux | 文档「仅支持 Linux，且需要 nftables」 |
| `tun.include-uid*` / `exclude-uid*` | 仅 Linux | 文档「UID 规则仅在 Linux 下被支持」 |
| `tun.include-mac-address` / `exclude-mac-address` | 仅 Linux | 文档「仅支持 Linux」 |
| `tun.include-android-user` / `include-package` / `exclude-package` | 仅 Android | 文档「Android 用户和应用规则仅在 Android 下被支持」 |
| `tun.recvmsgx` / `sendmsgx` | 仅 macOS | 源码注释 `darwin special config` |

不是平台限制、但要说清的依赖：`include-interface` 与 `exclude-interface` 互斥；`include-uid*` 需要
`auto-route`；`route-*-address-set` 需要 nftables、`auto-route` 和 `auto-redirect`；
`dns-mode: hijack` 在 Windows 需要 `strict-route`、在 Linux 需要 `auto-redirect`；`inet6-address` 需要
顶层的 `ipv6: true`；`congestion-controller` 只在 `stack: mips` 下生效；macOS 的 TUN 网卡名只能是
`utun` 开头。

## 运行时配置

平台特化项照旧写进 `runtime.yaml`：用户的设置可能跨设备共用（同一份 `settings.yaml` 给路由器用），
程序不替用户决定哪些键该留着。页面上分组的只是「这台机器上会不会被内核读」。

## 测试策略

- 元数据表覆盖默认配置里的每个字段路径（漏写标题就红）。
- 平台分组：TUN 的 Linux 字段、macOS 字段、Android 字段各自在对的组里。
- 数字过滤：非数字字符被过滤掉，留下的值能解析成数字。
- 既有的配置读写测试继续通过。
