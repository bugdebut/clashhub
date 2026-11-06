# 初始化 Git 仓库与提交约定

日期：2026-11-07

## 目标

1. 把项目纳入 Git 版本管理：初始化仓库、忽略构建产物与运行数据、统一文本文件的行尾。
2. 区分 agent 提交与别人的提交：agent 的提交带尾注，标题固定为 `<type>(<scope>): <subject>`，并且要写更新记录。

## 验收标准

- 仓库初始化在 `main` 分支上，构建产物（`target/`、`dist/`）、运行数据（`core/`、`subscribes/`、`*.sqlite3`）与编辑器目录（`.idea/`）不被跟踪。
- `.gitattributes` 让文本文件以 LF 存入仓库，批处理与 PowerShell 脚本在 Windows 上检出为 CRLF，二进制文件不做转换。
- agent 的提交（带 `Co-Authored-By: Claude Code` 或 `Agent: Codex` 尾注）标题必须符合 `<type>(<scope>): <subject>`，且必须暂存 `CHANGELOG.md` 的改动；不合规时提交被拒绝，并说明原因。
- 别人的提交（无尾注）标题不受限制，不被钩子挡住。
- 钩子与提交模板随仓库一起走（`.githooks/`），新克隆的仓库跑一条命令即可启用。

## 影响范围

- 仓库配置：`.gitignore`、`.gitattributes`、`.githooks/commit-msg`、`.githooks/README.md`、`.gitmessage`、`CHANGELOG.md`、`CONTRIBUTING.md`。
- 文档：`AGENTS.md`（提交约定一节）、`README.md`（仓库说明）。
- 不涉及任何 Rust 代码。

## 依赖与技术栈

不新增 crate。钩子用 POSIX `sh`，macOS 与 Linux 都能跑。

## 实施步骤

1. 写 `.gitignore` 与 `.gitattributes`。
2. 写 `.githooks/commit-msg` 与 `.gitmessage`。
3. `git init -b main`，设 `core.hooksPath=.githooks` 与 `commit.template=.gitmessage`。
4. 写 `CHANGELOG.md` 与 `CONTRIBUTING.md`，在 `AGENTS.md` 里补提交约定。
5. 首次提交。

## 风险与限制

- 钩子只在本地配置里启用（`core.hooksPath`），新克隆的仓库要手动跑一次 `git config core.hooksPath .githooks`；`CONTRIBUTING.md` 写明了这条命令。
- `wc -m` 按字符数算标题长度，中文一个字算一个。

## 实施记录（2026-11-07）

- 仓库：`git init -b main`；本地配置 `core.hooksPath=.githooks` 与 `commit.template=.gitmessage`。
- `.gitignore`：忽略 `target/`、`dist/`、`core/`、`subscribes/`、`*.sqlite3`、`.idea/`、`.vscode/`、日志与环境变量文件、macOS 元数据。
- `.gitattributes`：文本以 LF 存入仓库，批处理与 PowerShell 检出为 CRLF，图片与字体等二进制文件不转换，`Cargo.lock` 与生成目录标记为 linguist-generated，Markdown 按 markdown 做差异。
- `.githooks/commit-msg`：识别 `Co-Authored-By: Claude Code` 与 `Agent: Codex` 两种尾注；带尾注的提交校验标题格式、标题长度（≤100 字符）与是否暂存了 `CHANGELOG.md`；无尾注的提交直接放行。
- `.gitmessage`：提交模板，写明类型、scope、subject 写法与尾注。
- `CHANGELOG.md` 与 `CONTRIBUTING.md`：更新记录与提交约定；`AGENTS.md` 增「Commit conventions」一节；`README.md` 增「Repository」一节。
- 测试：在临时仓库里逐条验证钩子——无尾注放行、标题不合规被拒、缺 `CHANGELOG.md` 被拒、标题超长被拒、条件齐备放行；再在真实仓库里用暂存改动确认 `git commit` 确实被拦截。
- 首次提交：`chore(repo): 初始化 Git 仓库与提交约定`（516 个文件）。
- 未验证：钩子在 Windows 上的行为（`sh` 与 `wc -m` 的差异）未测。
