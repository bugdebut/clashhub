# 开发效率三件套：CI 跑 dev + 门禁脚本 + 验证脚本入库

## 规划

**目标**（用户在本轮明确选定的三件套）

1. **CI 跑 dev** ✓：`.github/workflows/ci.yml` 的触发分支加上 `dev` ✓，
   门禁在 **Windows 与 macOS 两个平台各跑一遍** ✓（矩阵并行 ✓）。
2. **门禁脚本入库** ✓：新增 `scripts/check.ps1`（Windows ✓）与 `scripts/check.sh`（macOS/Linux ✓）✓，
   README / AGENTS.md / docs/agent-workflow.md 改成指向脚本 ✓。
3. **验证脚本入库** ✓：本轮手写的隔离验证工具（假内核 ✓、隔离 APPDATA ✓、截图/点击/滚轮 ✓）
   收进 `scripts/verify/` ✓，并写 `scripts/verify/README.md` ✓。

**为什么是这三件**（量过的事实）

| 损耗 | 现在的样子 | 改完的样子 |
|---|---|---|
| 反馈晚 | CI 只在 `main` 上跑 ✓ → `dev` 上推完**没有反馈** ✓ | `dev` 每次推送都跑 ✓ |
| 平台盲区 | 门禁只在 `macos-latest` 跑 ✓ → **Windows 那一半代码从来没被 CI 编过** ✓ | 矩阵两个平台各跑一遍 ✓ |
| 手搓长命令 | 四道门禁每次都要手拼 `vcvars64` + 四条 `cargo` ✓ | `scripts/check.ps1` / `scripts/check.sh` 一条命令 ✓ |
| 验证工具丢失 | 隔离验证的脚本在 `target/` 下 ✓ → 一次清理就没了 ✓（本轮已经丢过两轮 ✓） | 收进 `scripts/verify/` ✓，跟着仓库走 ✓ |

**验收标准**

1. `git push origin dev` 后，CI 在 `macos-latest` 与 `windows-latest` 上各跑一遍四道门禁 ✓。
2. `pwsh -NoProfile -File scripts\check.ps1` 在本机跑完四道门禁 ✓，每道打印自己的退出码 ✓，
   有一道没过时脚本的退出码非零 ✓。
3. `bash scripts/check.sh` 同样四道 ✓（本机是 Windows ✓ → **未运行** ✓，由 CI 验证 ✓）。
4. `scripts/verify/` 下的三个脚本 + README 都在仓库里 ✓，用法写在 README 里 ✓；
   本机跑一遍假内核 + 隔离 APPDATA ✓，证明能用 ✓。
5. README / AGENTS.md / docs/agent-workflow.md 指向脚本 ✓，不再让人手拼命令 ✓。
6. 四道门禁本身仍然全绿 ✓（本次不改产品代码 ✓，但仍要跑 ✓）。

**受影响 ID**

没有页面或区域改动 ✓ → `docs/ui-map.md` 与 `ui-regions.json` **不动** ✓。

**改动范围**

| 文件 | 改什么 |
|---|---|
| `.github/workflows/ci.yml` | 触发分支加 `dev` ✓；门禁改成 macOS + Windows 矩阵 ✓；跑仓库里的脚本 ✓ |
| `scripts/check.ps1`（新） | Windows 的四道门禁 ✓，自己准备 MSVC 环境 ✓ |
| `scripts/check.sh`（新） | macOS/Linux 的四道门禁 ✓ |
| `scripts/verify/fake-core.ps1`（新） | 假内核 ✓：按订阅库造 `/proxies` 等接口 ✓ |
| `scripts/verify/prepare-appdata.ps1`（新） | 隔离的 APPDATA 副本 ✓ + 关掉自动启动 ✓ + 把控制器指向假内核 ✓ |
| `scripts/verify/capture.ps1`（新） | 截图 / 点击 / 滚轮 ✓ |
| `scripts/verify/README.md`（新） | 整套用法 ✓ |
| `docs/technology/stack.md` | 记下这套工具与验证命令 ✓ |
| `docs/agent-workflow.md`、`AGENTS.md`、`README.md` | 门禁指向脚本 ✓ |
| `docs/decisions/0045-ci-matrix-and-gate-scripts.md`（新） | 取舍与后果 ✓ |
| `CHANGELOG.md` | Unreleased 加条目 ✓ |

**风险**

- **Windows CI 能不能开窗** ✓：页面测试用 GPUI Kit 的 test-support ✓，本机 Windows 上 759 个测试全过 ✓；
  但 CI 的 Windows runner 跑在会话 0 里 ✓，开窗可能失败 ✓ → 风险写在这里 ✓，真出问题就把 Windows 的
  `cargo test` 挪回只在 macOS 跑 ✓（**现在不改** ✓）。
- **Windows 上的链接器** ✓：测试要链接 ✓ → `check.ps1` 自己调 `vcvars64.bat` ✓。
- **矩阵多烧一份 CI 时间** ✓：两个作业**并行** ✓，墙钟时间不变 ✓。
- **`scripts/verify/` 依赖 sqlite3** ✓：macOS 自带 ✓；Windows 上要装 sqlite3 ✓（脚本会找 PATH ✓ 与
  winget 的 platform-tools ✓，找不到就明说 ✓）。
- **假内核只能过 TCP** ✓：程序与内核之间走的是**本地套接字 / 命名管道** ✓（ADR 0036 ✓、ADR 0044 ✓）✓，
  Windows 上的管道名是固定的 ✓ → 隔离副本靠改 `runtime.yaml` 去掉管道 ✓、改用 `external-controller` ✓ →
  程序就会走 HTTP ✓；代价是**改了 mihomo 设置会重写 runtime.yaml** ✓，管道又被写回去 ✓ →
  重新跑一次 `prepare-appdata.ps1` 即可 ✓。

## 设计

见 `docs/decisions/0045-ci-matrix-and-gate-scripts.md`（取舍与后果 ✓）。
本次是**工作流 / 构建工具**的变更 ✓，不碰页面与模块 ✓ → 不写 `docs/designs/` ✓。

## 文档

`README.md`（Quality gates ✓）、`AGENTS.md`（门禁指向脚本 ✓）、
`docs/agent-workflow.md`（gate sequence ✓）、`docs/technology/stack.md`（工具与验证命令 ✓）、
`CHANGELOG.md` ✓。
