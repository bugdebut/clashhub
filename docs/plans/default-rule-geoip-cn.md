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

（待执行后补全）
