# 计划：macOS 构建发布产物改为 dmg

## 目标

1. macOS 的发布产物从「`ClashHub.app` 打成的 zip」改成 dmg。
2. 名字与另外两个平台同构：`ClashHub-<版本>-macos-<架构>.dmg`，供程序自更新按名字挑资产。
3. CI（`.github/workflows/build.yml` 的 macos job）上传 dmg，发布说明跟着改。

## 现状

- `scripts/build-macos-app.sh`：编译 → 组 `dist/ClashHub.app`（Info.plist、图标）→ ad-hoc `codesign` → 完事，不出镜像。
- `.github/workflows/build.yml` 的 macos job：跑脚本 → 自己 `zip -r ClashHub-<版本>-macos-<uname -m>.zip ClashHub.app` → 上传。
- 因此 v0.3.1 的 mac 资产是 `ClashHub-0.3.1-macos-arm64.zip`。

## 影响的页面 / 区域

- 无。这是打包与发布流程，不涉及 `page.*` 与 `shell.*`。

## 影响的模块 / 脚本

- `scripts/build-macos-app.sh`：签名之后用 `hdiutil` 打 dmg，内含 `ClashHub.app` 与指向 `/Applications` 的软链接。
- `.github/workflows/build.yml`：macos job 改成上传 dmg；artifact 也收 dmg；发布说明文字改成 dmg。
- `README.md`：mac 产物的说法跟着改。
- `docs/plans/app-self-update.md` 与设计文档里的资产名一致（`.dmg`）。

## 验收标准

1. 脚本跑完，`dist/` 里有 `ClashHub-<版本>-macos-<架构>.dmg`。
2. 挂载后看到 `ClashHub.app` 和 `Applications` 快捷方式（拖进去就装好）。
3. 名字带版本与架构，和自更新的选资产规则对得上。
4. CI 的 macos job 上传的是 dmg，不再是 zip；发布说明不再写「应用包（zip）」。
5. `.app` 仍然生成（dmg 是从它打的，artifact 里也留一份 `.app` 便于排查）。
6. 其余检查不受影响：`scripts/check.ps1` 这四项与打包脚本无关，但仍要跑一次确认没有连带破坏。

## 测试

- 本机是 Windows，脚本跑不了（`uname -s` 不是 Darwin 会直接退出）。能做的只有：
  - `bash -n` 语法检查（Git for Windows 的 bash）；
  - 逐条核对 `hdiutil` 的参数与顺序；
  - 在 CI 上真跑一次（push 到 main 才有，本轮不 push）。
- 因此「dmg 真的能挂载」这条在本机**未验证**，报告里如实写明。

## 风险

- **签名顺序**：必须先签 `.app` 再打 dmg。dmg 里是已签名的 bundle，反过来签会把签名打掉。
- **不签 dmg 本身**：只签 bundle。真要公证（notarize）是另一件事，本轮不做，文档里写明。
- **`hdiutil` 在 CI 上可能因为残留挂载点失败**：脚本里先 `hdiutil detach` 同名卷，再 `create`。
- **不再发 zip**：用惯 zip 的人拿不到 zip 了；按用户要求改成 dmg，文档里说明「要 zip 可以自己打」。

## 结果（2026-12-14）

- `scripts/build-macos-app.sh`：签名之后新增一段打 dmg —— 暂存目录里放 `ClashHub.app` 与指向
  `/Applications` 的软链接，先 `hdiutil detach` 同名卷，再 `hdiutil create -format UDZO`。
- `.github/workflows/build.yml`：macos 作业改名「Build the application bundle and the disk image」，
  产物名改成 `ClashHub-<版本>-macos-<架构>.dmg`，artifact 同时收 dmg 与 `.app`，上传 dmg。
- 发布说明文字改成 dmg。`README.md` 的 mac 打包段落与 `docs/ui-map.md`、`CHANGELOG.md` 同步。
- 验证：`bash -n scripts/build-macos-app.sh` **通过**（Git for Windows 的 bash）；
  **`hdiutil` 没跑过** —— 本机是 Windows，镜像能不能挂载、CI 能不能出 dmg 都未验证。
