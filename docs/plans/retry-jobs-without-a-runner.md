# 没拿到机器的作业自动重跑

## 目标

CI 与 Build 在 `main` 上因为「排队 15 分钟没拿到 arm64 的 macOS 机器」被取消时，让 GitHub 自己把那些作业重跑，不用人盯着。

## 做法

新工作流 `.github/workflows/retry.yml`：

- `on: workflow_run`（CI、Build 完成时触发，只看 `main`）。
- 只重跑「`conclusion=cancelled` 且 `runner_id=0`」的作业——也就是从没拿到机器的；真正跑过并失败的作业不动。
- 用 `gh run rerun <run> --job <作业>`，只重跑那一个作业。
- 上限两道：触发的那次运行 `run_attempt < 4`（最多共 4 次尝试）；运行创建超过 1 小时不再重跑（不依赖 attempt 语义的保险）。
- `permissions: actions: write`（仓库默认是 `read`）。

## 验证

- 用真实的第 1 次尝试验证筛选条件：Build 只选中 `macOS`（`cancelled`、`runner=0`），三个成功的作业（runner 非 0）没被选中；CI 只选中它唯一的作业。
- YAML 用 ruby 的 Psych 解析通过。
- 没有在真实运行上试过自动重跑本身。

## 风险

- 作业级重跑时，它依赖的作业（Build 的 macOS 依赖 `release` 的输出）是否沿用上一次的输出，没有验证过；若因此失败，改成整轮重跑。
- 这只是让「排队被取消」自己恢复，不解决 arm64 机器难排的根因。
