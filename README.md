<p align="center">
  <img src="src/icon/web/cat-256.png" width="128" alt="ClashHub 的图标：一只猫头">
</p>

<h1 align="center">ClashHub</h1>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="许可证：AGPL v3"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey" alt="平台：Windows / macOS / Linux">
  <img src="https://img.shields.io/badge/core-mihomo-orange" alt="内核：mihomo">
  <a href="https://github.com/bugdebut/clashhub/releases"><img src="https://img.shields.io/github/v/release/bugdebut/clashhub" alt="最新版本"></a>
</p>

**ClashHub 是 mihomo（Clash Meta）内核的桌面客户端。**

订阅、节点、分流规则、连接、日志 —— 这些平时散在 YAML 里的东西，它都放进一个窗口，点点就能改。
改完它照旧写成 mihomo 认识的配置，真正干活的内核还是你那个 mihomo，不是另起一套。

## 它帮你省掉哪些事

- **订阅**：粘链接就行，mihomo 的 YAML / Base64、通用分享链接列表（明文或 Base64）、v2rayN 链接与 v2ray / sing-box / SIP008 / Clash JSON 都能导入，统一转成明文 mihomo YAML；链接支持 `ss`、`ssr`、`vmess`、`vless`、`trojan`、`hysteria`、`hysteria2`、`tuic`、`wireguard`、`socks5`、`http(s)`。到期前七天卡片上会提醒。
- **节点**：一张表看完所有节点，延迟分色，能单测也能成组测；测出来的延迟存进数据库，内核没开时也还看得见。
- **分流**：路由规则 → 策略组 → 出口分组 → 节点，四层在一页里，还有一张桑基图看流量往哪走。
- **连接**：内核当前的连接一条条列出来，命中哪条规则、走了哪条链路一目了然；可以断一条，也可以一次全断。
- **内核**：装、起、停、换版本、看日志，不用再开一个终端窗口。
- **升级**：关于页点「检查更新」，Windows 上它能自己换掉自己再启动；macOS 下 dmg 打开拖进「应用程序」。

## 下载安装

到 [Releases](https://github.com/bugdebut/clashhub/releases) 下对应系统的包：

| 系统 | 文件 | 怎么装 |
| --- | --- | --- |
| Windows（x64 / ARM64） | `ClashHub-<版本>-windows-<架构>.zip` | 解压，双击 `ClashHub.exe` |
| macOS（Intel / Apple Silicon） | `ClashHub-<版本>-macos-<架构>.dmg` | 打开镜像，把 `ClashHub.app` 拖进「应用程序」 |
| Linux（x86_64） | `clashhub-<版本>-linux-x86_64.tar.gz` | 解压出 `clashhub/`，把 `bin/ClashHub` 放到 `/usr/local/bin`，`share/` 里的图标与菜单入口放到 `/usr/share` |

> macOS 上包是临时签名的：第一次打开如果被拦，右键 →「打开」，或者到「系统设置 → 隐私与安全性」里放行。

## 第一次打开

程序先做初始化：把 mihomo 内核和 `geoip.dat` / `geosite.dat` / `country.mmdb` / `ASN.mmdb` 下到数据目录（约 38 MB）。
这一步要能连上 `testingcf.jsdelivr.net`，连不上会停在这一页并说清楚是哪个文件、为什么失败。

接着：

1. 到「订阅」加一条订阅，等它下完。
2. 到「节点」看看节点测出来多少延迟。
3. 到「分流策略」确认策略组挑的出口是你想要的。
4. 想要全局接管（TUN），在「Mihomo 配置」里打开 TUN —— Windows 上会要管理员权限。

关掉主窗口程序**不会退出**：它会留在托盘（Windows）或菜单栏（macOS），点图标还能把窗口叫回来，也可以从那里真正退出。

主窗口在独立的子进程里运行：关掉窗口后这个子进程就退出，把窗口占的显存与内存还给系统，托盘宿主继续留在后台。

## 窗口里有什么

| 页面 | 干什么 |
| --- | --- |
| 概览 | 本机出口地址的 IP 综合报告（数据来自 [IPOK](https://ipok.io)）、上下行流量曲线、内核内存 |
| 订阅 | 添加 / 编辑 / 更新订阅，看每条的节点数和更新时间 |
| 节点 | 所有节点一张表：延迟、协议、UDP/UOT/TFO 能力、所属订阅 |
| 分流策略 | 路由规则、策略组、出口分组、策略视图四个页签；策略视图里有「策略管理」，能把整套策略导出成一个 YAML（连 DNS 分流一起，但不含节点），也能把别人的导进来；旁边的「策略分享」把这份 YAML 直接贴到仓库的分享模板里 |
| 连接 | 当前连接与已关闭连接；右键断一条，右上角一次全断 |
| 日志 | 程序日志与内核日志，可暂停、可翻历史 |
| 测试 | 出口检测、解锁检测 |
| 设置 | 程序配置、内核管理、Mihomo 配置 |
| 关于 | 版本、仓库、检查更新 |

每个页面长什么样、按钮都在哪，看线上介绍站：<https://bugdebut.github.io/clashhub/> ——
每次发布新版本时由 `.github/workflows/docs.yml` 重新发布一份，截图里的订阅、节点与出口地址全是编的。

## 数据放在哪

| 系统 | 目录 |
| --- | --- |
| Windows | `%APPDATA%\clashhub` |
| macOS | `~/Library/Application Support/clashhub` |
| Linux | `$XDG_DATA_HOME/clashhub` 或 `~/.local/share/clashhub` |

里面大致是：`core/`（内核与它的日志）、`subscribes/`（订阅原文）、`subscriptions.sqlite3`（节点、分组、策略）、
`runtime.yaml`（每次改动现生成，删掉没事）、`application.yaml` / `settings.yaml`（程序与 mihomo 的设置）、`logs/`。

## 遇到问题

- **BUG**：用 [BUG 反馈](issues/new?template=bug_report.yml) 模板，把版本、系统、复现步骤和日志贴上来。日志在数据目录的 `logs/` 下（`clashhub.log`、`mihomo.log`）。
- **功能建议**：用 [功能建议](issues/new?template=feature_request.yml) 模板，先说清你想解决什么问题。
- **分享策略**：用 [策略分享](issues/new?template=policy_share.yml) 模板。「导出」写出的文件里没有节点、订阅地址和密码，只有规则、分组条件、geo 设置和 DNS 分流（`nameserver-policy` 这些，去掉由节点生成的两条 nameserver）；但分组条件是拿节点名去匹配的，可能带着机场的字样，贴之前看一眼。

## 自己编译

需要 Rust 的 stable 工具链（跟着仓库的 `rust-toolchain.toml` 走）和各平台的编译依赖，见 [GPUI Kit 安装说明](https://gpui-kit.com/docs/installation)。

```bash
cargo run                 # 调试运行（dev profile 开了 opt-level = 1，动画和滚动更顺）
cargo build --release     # 发布构建
```

打包成能双击的产物：

```bash
scripts/build-macos-app.sh      # dist/ClashHub.app 与 dist/ClashHub-<版本>-macos-<架构>.dmg
scripts/build-linux.sh          # dist/clashhub-<版本>-linux-x86_64.tar.gz
powershell -File scripts\build-windows.ps1        # dist/ClashHub-<版本>-windows-x86_64.zip
powershell -File scripts\build-windows.ps1 -Arm64 # ARM64
```

提交前跑门禁（格式、编译、测试、lint 四项，CI 跑的是同一套脚本）：

```bash
scripts/check.sh                                  # macOS / Linux
pwsh -NoProfile -File scripts\check.ps1           # Windows
```

## 想改这个项目

- 代码怎么分层、每个页面归谁：`docs/architecture.md` 与 `docs/ui-map.md`
- 给 AI 代理干活前先读：`AGENTS.md`（规划 → 设计 → 编码 → 测试 → 文档）
- 提交规范、分支、钩子：`CONTRIBUTING.md`
- 功能细节的长文（旧版 README 全文，英文）：`docs/features-detail.md`

## 许可证

本项目采用 **GNU Affero 通用公共许可证第 3 版**（AGPL-3.0-only），全文见 [LICENSE](LICENSE)。

用人话说：

- 你可以随便用、随便改、随便分发，商用也行。
- 分发时**必须**带上许可证和源码（或获取源码的方式），改动过的地方要说明。
- 如果你把它改一改放在服务器上给别人通过网络用（比如做成在线面板），**也要把源码提供给用的人** —— 这是 AGPL 比 GPL 多出来的那一条。

以上不是法律意见；要维权或商用，请直接看 [LICENSE](LICENSE) 原文。
