# 默认规则 GEOSITE,cn 改为 GEOIP,cn：规划

## 目标

- 把内置默认策略（`src/config/default_policy.yaml`，`page.policy_groups` 的默认规则来源）中的 `GEOSITE,cn,国内网站` 改为 `GEOIP,cn,国内网站`。
- 本机跑 macOS 门禁与 release 构建，替换本地安装的 `/Applications/ClashHub.app`。
- 推送 `dev`，由 GitHub Actions 的 CI 工作流完成 Windows 门禁（含 macOS 矩阵）。

## 验收标准

1. `src/config/default_policy.yaml` 中国内网站规则由 `GEOSITE,cn` 变为 `GEOIP,cn`，其余规则不变，条数仍为 39。
2. 单测钉住默认规则含 `GEOIP,cn → 国内网站`、不含 `GEOSITE,cn`。
3. `bash scripts/check.sh` 四项退出码均为 0。
4. 提交并推送 `dev` 后，GitHub CI 运行结果中 Windows 作业通过（记录运行链接/结论）。
5. `scripts/build-macos-app.sh` 产出 0.5.0 的 `dist/ClashHub.app` 与 `dist/ClashHub-0.5.0-macos-arm64.dmg`，并替换 `/Applications/ClashHub.app`。

## 影响范围

- 区域 ID：`page.policy_groups`（默认规则来源，无界面布局改动）。
- 代码：`src/config/default_policy.yaml`、`src/features/default_policy/mod.rs`（单测）。
- 文档：本计划、`CHANGELOG.md` Unreleased。

## 风险与假设

- 默认策略只在空数据库写入或用户应用「内置默认策略」时生效；本机已有数据库中的旧 `GEOSITE,cn` 行不会因替换程序自动改写（不擅自改用户数据）。
- `GEOIP,cn` 不带 `no-resolve`，内核会对未命中的域名按目标地址所属国家匹配；是否加 `no-resolve` 按用户原话保持为不加。
- GitHub 工作流需推送权限与触发的 CI；Windows 本地无法运行 `scripts/check.ps1`，由 CI 覆盖。
- 替换本地安装时保留用户数据目录与正在运行的内核服务，只替换应用包并重启宿主。

## 验证命令

- `bash scripts/check.sh`
- `git push` 后 `gh run list/watch`
- `bash scripts/build-macos-app.sh`
- `defaults read /Applications/ClashHub.app/Contents/Info CFBundleShortVersionString`

## 实施记录

- 代码：`src/config/default_policy.yaml` 的 `- GEOSITE,cn,国内网站` 改为 `- GEOIP,cn,国内网站`；`src/features/default_policy/mod.rs` 新增 `the_domestic_rule_matches_cn_addresses_by_geoip`；`CHANGELOG.md` Unreleased 记录。
- 本地门禁（`bash scripts/check.sh`，stable-aarch64-apple-darwin / rustc 1.100.1）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（**962 通过 / 0 失败 / 2 忽略**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。
- 提交与推送：`b547195`（macOS 浮窗边框与右键面板锚点对齐 Windows）、`a1e6825`（默认国内规则 GEOSITE,cn → GEOIP,cn）已推送到 `origin/dev`。
- GitHub Actions CI run [`51729641356`](https://github.com/bugdebut/clashhub/actions/runs/51729641356)：`windows-latest` **success**、`windows-11-arm` **success**；`macos-latest` / `macos-26` / `macos-15` 在云端排队后被 cancelled（整体 run 因此标记 failure），macOS 门禁以本地 `scripts/check.sh` 为准。
- 本地 release：`bash scripts/build-macos-app.sh` 退出码 0（release 编译 4m00s），产出 `dist/ClashHub.app`（0.5.0，ad-hoc 签名校验通过）与 `dist/ClashHub-0.5.0-macos-arm64.dmg`（13 MB）。
- 本地安装：`/Applications/ClashHub.app` 从 0.4.0 原子替换为 0.5.0，旧版移到 `dist/ClashHub.app.backup-0.4.0-20261225-132202`；新宿主 pid 94261，日志 `程序启动（版本 0.5.0）` 与 `程序启动时重启了内核服务`；内核服务 pid 586 未变，mihomo 由服务重启为新 pid 94297。
- 说明：默认规则改动只影响空数据库的新安装与「内置默认策略」预置；本机已有数据库 `routing_rules` 仍为旧的 `GEOSITE,cn`（未擅自修改用户数据），`runtime.yaml` 也仍为旧规则。

