# 计划：geodata 预下载（内核启动阶段二）

## 目标

在启动 mihomo 之前，由应用把内核启动所需的 geodata 下载到应用数据目录。内核从本地读取，不再依赖内核内部 DNS 解析下载域名，从而让"启动内核"在本机可用。

## 背景与已验证结论

- 内核启动（`mihomo -t` 与真实启动）时会下载 `country.mmdb`、`geoip.dat`、`geosite.dat`。默认 `dns.fallback-filter` 启用了 geoip 与 geosite，因此必须有这些文件。
- 本机内核 DNS 无法解析下载域名，导致启动失败（见 `docs/plans/core-process-control.md`）。
- 本次验证（2026-10-31）：用 `curl` 下载三个文件（分别 7.6 MB、16.5 MB、4.4 MB）全部成功，HTTP 200。把它们放进数据目录后，`mihomo -d <dir> -f runtime.yaml -t` **直接通过**（退出码 0，"test is successful"），内核未再联网下载。这证明预下载方案可行。
- 文件名与位置：`<数据目录>/geoip.dat`、`<数据目录>/geosite.dat`、`<数据目录>/country.mmdb`，由 `-d` 指定的目录解析。
- `geox-url.asn` 未出现在启动所需文件中，本次不下载。（后来 ADR 0025 改了这条：`IP-ASN` 规则要用 `ASN.mmdb`，内核自己下载会卡在 GitHub 上，所以预下载清单里加上了它。）

## 验收标准

1. 点击"启动"时，若 geodata 缺失或损坏，应用先下载到数据目录，再执行 `mihomo -t` 与启动。
2. 下载期间页面显示进度（已下载字节、总大小、速率），与内核下载进度的展示风格一致。
3. 下载失败时，状态显示"启动失败"，并给出失败的文件名与原因（不静默）。
4. 下载必须是原子的：先写临时文件，成功后再替换，避免留下截断文件导致内核启动失败。
5. 已存在且完整的 geodata 不重复下载。
6. 在本机，点击"启动"后内核能进入运行状态（真实端到端验证）。
7. 门禁通过：fmt、check、clippy（`-D warnings`）、test。

## 范围

- `src/features/core_manager/geodata.rs`（新）：geodata 文件清单、存在性检查、下载（带进度回调）、原子写入。
- `src/features/core_manager/mod.rs`：注册模块，提供 geodata 目录路径。
- `src/app.rs`：启动流程在 `start_core` 中插入 geodata 准备步骤，并把进度回写到 `CoreRunState`。
- `src/pages/settings/core.rs`：`Starting` 状态显示 geodata 下载进度。
- 文档：设计、架构、README（geodata 不再是阻塞项）、UI 地图（如行为变化）。

## 非目标

- 不做 geodata 的定期自动更新（`geo-auto-update` 保持关闭）。
- 不下载 `asn` 数据库。（后来 ADR 0025 改了这条，见上。）
- 不修改用户的 DNS 配置（不关闭 `fallback-filter`）。
- 不做 geodata 的版本校验或签名校验（上游无签名，仅校验非空与 HTTP 成功）。

## 风险

- **下载源不可达**：`testingcf.jsdelivr.net` 在某些网络下不可用。需要在失败信息里说明源地址，并允许用户重试。
- **文件较大**：合计约 29 MB，下载需在后台线程进行，不能阻塞 UI。（加上 `ASN.mmdb` 之后约 38 MB。）
- **半成品文件**：中断的下载不能被当作完整文件。通过临时文件 + 重命名解决。
- **进度展示的并发**：下载线程与 UI 之间只通过通道或共享只读状态通信，与内核下载的模式一致。

## 回退

删除 `geodata.rs` 与启动流程中的准备步骤即可恢复原行为。已下载的 geodata 文件是派生数据，删除不影响用户配置。

## 状态

- [x] 规划
- [x] 设计（见 `docs/designs/geodata-predownload.md`）
- [x] 编码
- [x] 测试
- [x] 文档

## 交付结果与验证

- 启动时缺失的 geodata 由应用下载到数据目录；已存在且非空的文件不重复下载（用户确认：停止后重启，页面不再出现下载）。
- 下载先写 `*.tmp` 再重命名；HTTP 非 2xx 与空内容均被拒绝，不会留下错误页面或空文件（本地服务测试覆盖）。
- 下载失败时启动不继续，不会用不完整的数据启动内核。
- 真实端到端：点击启动，geodata 下载后内核进入运行状态（用户确认）。停止正常（用户确认）。
- 重启不重新下载：文件修改时间与内核日志均证实（文件时间保持首次下载时间，内核只加载本地文件）。
- 门禁：`cargo fmt --check`、`cargo check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test`（64 passed）均退出码 0。

## 实际偏差与修正

- **进度显示**：验收标准 2 要求显示已下载字节、总大小与速率。实际只显示文件序号与文件名，字节与速率的界面展示未实现。进度数据（`GeodataProgress`）已经采集，展示待补，记为未完成。
- **"0/0" 误显示**：重启时页面曾显示"正在下载 geodata（0/0）"。原因是启动期间默认进度快照被写入状态。已修正：只有 `total_files > 0` 的快照才会进入 `Starting`，无需下载时显示"启动中…"。
- **安装状态**：空闲时显示"已安装 {版本}"，由用户选择确定。

## 未完成

- geodata 下载进度的字节数与速率展示（见上）。
- 下载源 `testingcf.jsdelivr.net` 不可达时，没有备用源或手动导入入口。
- 已下载 geodata 的定期更新（`geo-auto-update` 仍关闭，非本次范围）。
