# 策略导入导出带上 DNS 分流：规划

## 要解决的问题

策略文件现在只带出口分组、策略组、路由规则和 geo 读取方式。分流真正落地的另一半在 Mihomo 配置的
`dns` 段里：`nameserver-policy` 按 `geosite:` 集合决定问哪台 DNS，`fallback-filter` 用
`geosite:` / `geoip:` 判定，`fake-ip-filter` 也用 `geosite:`。别人导入这份策略后，规则跟着走了，
DNS 分流没跟着走，同一份策略在两台机器上得到不同的结果。

而 `dns` 段里有两条是程序从节点生成的：`proxy-server-nameserver` 与
`proxy-server-nameserver-policy`（后者由每个节点的 `server` 域名生成，见
`runtime_config::generate_policy`）。导出它们等于把节点的服务器地址送出去。

## 范围

- **做**：策略文件新增 `dns:` 段，内容是 Mihomo 配置的整个 `dns` 段去掉
  `proxy-server-nameserver` 与 `proxy-server-nameserver-policy`；`GeoSettings` 补上
  `geosite-matcher`（它同样决定 `GEOSITE` 规则的匹配结果，属于「用 geo 的设置」）；导入确认时按
  `dns` 的顶层 key 逐条选「当前 / 配置里的」；选了「配置里的」才写回 Mihomo 配置并重生成
  `runtime.yaml`；两条导出路径（当前配置、已存预设）都走同一份清洗；策略管理列表的差异标签兼顾 DNS。
- **不做**：把 DNS 写进「应用预设」的路径（用户在问卷里选的是「导入确认时逐条选择后写入」）；
  对 `dns.listen` 这类本机单项做特殊处理（整段搬，靠逐条选择跳过）；给旧版本做文件迁移
  （旧版本忽略未知的 `dns:` 键，只是回写时丢掉这一段，属可接受降级）。

## 验收标准

1. `PolicyConfig::capture` 出来的 `dns` 段不含 `proxy-server-nameserver` 与
   `proxy-server-nameserver-policy`；文件里手写塞进去的这两条在 `from_yaml` 之后同样被剔除，
   两个方向都不流动。
2. 一台机器上导出的文件在另一台导入时，`nameserver-policy` / `fallback-filter` /
   `fake-ip-filter` / `fake-ip-filter-mode` 等与当前值不同的顶层 key 逐条出现在确认对话框里，
   默认「当前」。
3. 选「配置里的」的那些 key 写进 `settings.yaml` 的覆盖值，并出现在 `runtime.yaml` 的
   `dns` 段里；选「当前」的不动本机。
4. 「应用预设」不写 DNS。
5. 门禁 `scripts/check.ps1` 四项退出码全为 0。
6. `docs/ui-map.md` 的 `page.policy_groups` 条目与 `CHANGELOG.md` 的 Unreleased 记录本轮行为。

## 替代方案

| 方案 | 好处 | 不选的理由 |
|---|---|---|
| 只导出引用 geo 的三项 | 面最小 | 用户要整段：`respect-rules`、`enhanced-mode`、`fake-ip-range` 同样决定分流结果，缺了它们「完整复制」不成立 |
| 只排除 `proxy-server-nameserver` | 少排一条 | `proxy-server-nameserver-policy` 由节点域名生成，同样泄漏 |
| 导入时直接覆盖 DNS | 一步到位 | 会连 `listen`、缓存大小、`fake-ip-range` 一起改掉本机，用户要逐条选 |
| 把 DNS 也写进「应用预设」 | 重新应用旧预设能恢复 DNS | 应用预设是有副作用的窄操作，静默改 DNS 风险大；用户选了「导入确认时写入」 |
| 独立一份「Mihomo 配置」导入导出 | 概念清楚 | 用户要的是一份策略文件带走分流，多一个文件就是多一步手工 |

## 风险

- **本机项一起搬**：`dns.listen`、`dns.fake-ip-range` 之类会随整段出现；逐条选择是唯一闸门，
  默认「当前」，所以不改本机。
- **`respect-rules` 与不导出的键耦合**：`respect-rules: true` 依赖 `proxy-server-nameserver`，
  而后者不导出，导入方沿用自己的那条；两边不一致时行为可能不同，需要在确认对话框的说明文字里讲清楚。
- **手写的 `nameserver-policy`**：key 若被用户手写成本机节点域名，导出会带上。程序生成的条目只进
  `runtime.yaml`（`MihomoSettings::take_custom` 已经剔除 `GENERATED_NAMESERVERS`），
  所以 `settings.yaml` 里的都是用户手写的；本轮不去猜、不改用户手写的内容，写进设计文档的风险一节。
- **文件格式多一段**：旧版本忽略 `dns:`，回写时丢掉；新版本读旧文件时 `dns` 为空，不出现差异行。

## 结果（2026-12-14）

- 数据层、设置层、应用层、界面层四处都改完；`GeoSettings` 补了 `geosite-matcher`。
- 门禁 `scripts/check.ps1` 四项退出码 0：`fmt` ✓ / `check` ✓ / `test` ✓（**817 通过 / 0 失败 / 2 忽略**）/
  `clippy` ✓。
- 界面路径（导入 → 确认 → 写回）**没有在真机上手动验证**，只跑了单元测试；理由是不去动用户正在运行的
  内核与配置。
- 细节见 `docs/designs/policy-dns-export.md` 的「落地记录」一节。

## 真机补验（2026-12-15，Windows）

- 环境：debug 构建、隔离数据目录 `.tools/probe-appdata`（独立 mixed-port 17890 / external-controller
  127.0.0.1:17999）、真实屏幕 3840×2034 @ 200% 缩放；用户正在运行的 release 实例与托管内核未动 ✓。
- 路径：分流策略 → 策略视图 → 策略管理 → 导入 → 输入文件路径并「读取文件」（预览 0 条规则 ·
  0 个策略组 · 0 个出口分组，提示「这份配置的 geo 设置或 DNS 分流和现在不一样，导入时会再问一次」）→
  「导入」进入确认界面 ✓。
- 确认界面：差异代码视图（当前配置 → 配置文件）、geo 设置分组，以及滚动条目区里的
  **「DNS 分流：每一项保留哪一边」**分组；可见行为 fake-ip 名单 / take-ip 名单 / 哪些答案改用 fallback /
  按域名或集合指定 DNS，每行「当前 / 配置里的」按钮、默认选中「当前」✓。
- 选择与写回：点 fake-ip 名单的「配置里的」后蓝色选中态切到该按钮 ✓；点「继续导入」回到策略管理，
  新增预设 `import-dns-20261215-151643`（标签「设置与现在不同」、提示「已存入策略管理，还没有生效」✓），
  `policies/import-dns-20261215-151643.yaml` 的 `dns.fake-ip-filter` 为所选的 `[geosite:gfw]` ✓，
  `runtime.yaml` 的 `dns.fake-ip-filter` 同步写入 `[geosite:gfw]`，未改选的 `nameserver-policy`
  保持本机 3 项 ✓。
- 截图存于工作区忽略目录 `.tools/dg-*.png`（不入库）✓。
