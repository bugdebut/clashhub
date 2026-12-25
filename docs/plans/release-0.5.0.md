# 发布 0.5.0：规划

## 规划

**目标**

版本号升到 **0.5.0** 并提交变更，然后在本机构建 Windows x86_64 release 包。

**事实**

- 版本号来源只有 `Cargo.toml` 一处：关于页、启动日志、检查更新、打包脚本都读它；`Cargo.lock` 的根包条目同步。
- `dist/ClashHub-windows-x86_64/ClashHub.exe` 正被运行中的用户实例占用，不能替换或删除该目录。

**验收标准**

1. `Cargo.toml` 与 `Cargo.lock` 中 `clashhub` 的版本为 `0.5.0`。
2. `CHANGELOG.md` 的 Unreleased 记录版本号变更与订阅格式改动。
3. 提交符合仓库 agent 提交规范。
4. 产出 release 包 `dist/ClashHub-0.5.0-windows-x86_64.zip`，包内可执行文件与本次 release 构建产物一致。

## 设计

- 版本号只改 `Cargo.toml`，`Cargo.lock` 由 cargo 在检查时同步；打包脚本逻辑不改。
- 为避开运行中实例锁定的目录，本机 release 构建执行 `cargo build --release --target x86_64-pc-windows-msvc`，在 `.tools/` 新建临时暂存目录收集 `ClashHub.exe` 与 `CatHead-color.ico`，压缩到 `dist/ClashHub-0.5.0-windows-x86_64.zip`；被占用的 `dist/ClashHub-windows-x86_64/` 保持不动。

## 验证命令

- 门禁：`pwsh -NoProfile -File scripts/check.ps1`
- Release 构建：`cargo build --release --target x86_64-pc-windows-msvc`
- 包校验：解压 zip 并与 `target/x86_64-pc-windows-msvc/release/ClashHub.exe` 比较 SHA-256。
