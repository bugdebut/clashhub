# 计划：完善程序自身的升级功能

## 目标

1. 「检查更新」真的查得到：默认 `update-repository` 指向不存在的 `clashhub/clashhub`（GitHub 返回 404），改成实际的发布仓库。
2. 查到之后能装上：挑本平台的资产 → 下载（带进度）→ 校验（GitHub 资产自带的 sha256 digest）→ 换掉正在运行的程序 → 重启，而不是只给一个网页链接。
3. 装不上要说清楚为什么，并且不能把还能用的程序弄坏：换到一半失败要能回到原样。

## 现象与复现

- 现象：关于页点「检查更新」，显示「没查到新版本（可能没有网，或仓库里还没有发布）」。
- 本机 12:29 实测就是这句（截图 `check2.png`）。
- 原因不在网络：

  ```text
  GET https://api.github.com/repos/clashhub/clashhub          → 404
  GET https://api.github.com/repos/bugdebut/clashhub/releases/latest → v0.3.1，3 个资产
  ```

- 现有资产名（v0.3.1 实际发布的）：`ClashHub-0.3.1-windows-x86_64.zip`、`ClashHub-0.3.1-windows-arm64.zip`、`ClashHub-0.3.1-macos-arm64.zip`。
- 资产的 `digest` 字段（`sha256:…`）在 API 里是有的：校验可以真做，不是「假装校验」。

## 现在的实现

- `src/features/app_update/mod.rs` 只有一个 `fetch_latest_tag`：拿到 tag 就完事。
- `src/app.rs::check_app_update` 拿 `core_manager::is_newer_version` 比一下版本，把结果写进 `UpdateState`。
- `src/pages/about.rs` 把结果写成一行文字，有新版本时给一个「去看」按钮打开 releases 页。
- 也就是说：能查、能比、不能装。

## 影响的页面 / 区域

- `page.about`（关于，`src/pages/about.rs`）：检查更新那一行多出「下载并安装」与进度、结果。
- 不改导航、不改区域 ID、不加页面。

## 影响的模块

- `src/features/app_update/mod.rs`：读 release（html_url、body、assets）、选本平台资产、状态机、默认仓库。
- `src/features/app_update/install.rs`（新）：下载、校验 digest、暂存、换文件、重启、清理上个版本的残留。
- `src/pages/about.rs`：接上「下载并安装」与进度。
- `src/app.rs`：`check_app_update` 改成读整个 release；新增 `install_app_update`。
- `src/config/default.yaml`：`update-repository` 改成实际仓库。
- `src/main.rs` 启动时清掉上一次升级留下的 `ClashHub.exe.old`。

## 验收标准

1. 默认配置下「检查更新」拿得到最新 release 的 tag 与资产；不再因为仓库不存在而失败。
2. 当前 0.4.0、最新 v0.3.1 时显示「已经是最新了（0.4.0）」，不误报有新版本。
3. Windows 上点「下载并安装」：下载 zip → 校验 digest → 取出 `ClashHub.exe` → 换掉正在运行的程序 → 用新程序重启 → 旧进程退出；下次启动清掉 `.old`。
4. macOS 上：下载 dmg → 校验 → 打开镜像，提示把 ClashHub 拖进「应用程序」；不原地改 bundle（会破坏签名）。
5. 没有本平台资产（例如 Linux 现在没有 CI 产物）：说明「这个版本的发行包里没有适合这个平台的安装包」，并给 releases 页，不假装能装。
6. 下载、校验、换文件任一步失败：还能用的程序保持可用，错误说清是哪一步、为什么。
7. 门禁通过：`scripts/check.ps1`（fmt / check / test / clippy -D warnings）。

## 测试

- 单元测试：
  - 选资产：用 v0.3.1 真实资产名 + 将来 dmg 的名字，验证 windows/macos 各自的优先级与大小写。
  - 版本比较：复用 `core_manager::is_newer_version` 的既有测试。
  - digest：对得上、对不上、没有 digest 三种。
  - 从 zip 里只取 `ClashHub.exe`；zip 里没有它时报错。
  - 换文件：临时目录里假装一个 exe，换完内容变了、`.old` 在、`new` 不在。
  - 回滚：换名第二步失败时原文件仍在。
- 手动（`#[ignore]`）：真下载一次 v0.3.1 的 windows-x86_64 zip，验 digest，取出 exe，**不替换**正在运行的程序。

## 风险

- **换掉正在运行的 exe**：Windows 允许给运行中的 exe 改名，不允许删除；`.old` 只能在旧进程退出后删，所以放到下次启动清理。
- **程序目录可能不可写**（装在 Program Files）：换名失败就报错，不静默，也不假装升级成功。
- **macOS 不能原地自动更新**：dmg 换 bundle 会破坏 ad-hoc 签名。这条限制写进文档，不写「已支持全平台自动更新」。
- **Linux 没有 CI 产物**：不写一条永远跑不到的安装路径。
- **digest 字段是 GitHub 较新加的**：解析成 `Option`，没有就直说「这个版本没有校验和可对」。
- **升级会重启程序**：用户正在看的东西会回到首页；重启的时机由用户点按钮决定，不自动弹。

## 结果（2026-12-14）

- 代码：`src/features/app_update/mod.rs`（读 release、挑资产、安装计划、状态机）+
  `src/features/app_update/install.rs`（新：下载、校验、解包、换文件、重启、清理）+
  `src/pages/about.rs`（下载并安装与进度）+ `src/app.rs`（`check_app_update` 改写、新增 `install_app_update`）+
  `src/main.rs`（启动清理 `.old`）+ `src/config/default.yaml`（仓库）。
- 依赖：`ring`（已随 rustls 在树里，为 `ring::digest` 直接引用而写进 `Cargo.toml`）。
- 真机：`cargo test a_real_release_can_be_downloaded -- --ignored --nocapture` 通过 ——
  `v0.3.1` / `ClashHub-0.3.1-windows-x86_64.zip` / 14168902 字节 / `verified: true` / 2.15s。
- 门禁：见下方提交说明（`scripts/check.ps1` 四项退出码）。
- 未做：界面上的「下载并安装」按钮没在本机点过（要等下一次 release 才谈得上真装）；
  macOS 的 dmg 那条路只在 Windows 上写了代码，没跑过。
