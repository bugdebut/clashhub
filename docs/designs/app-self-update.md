# 设计：程序自更新（下载、校验、换掉自己、重启）

## 问题

现在的「检查更新」只到「告诉你有新版本」为止：`fetch_latest_tag` 拿 tag，页面给一个网页链接，
用户自己去下载、自己解压、自己替换、自己重启。默认仓库还写错成不存在的 `clashhub/clashhub`，
所以连「告诉你有新版本」都做不到。

## 决定

1. **仓库默认值改成实际的发布仓库**：`DEFAULT_REPOSITORY = "bugdebut/clashhub"`，
   `src/config/default.yaml` 的 `update-repository` 同步改。仍可由配置改到别的仓库（fork）。
2. **一次读整个 release**：`fetch_latest_release` 拿 `tag_name` / `html_url` / `body` / `assets`，
   资产带 `name` / `browser_download_url` / `size` / `digest`。
3. **选资产按打包脚本的命名来**（与三个 build 脚本一一对应）：
   - Windows：`ClashHub-<版本>-windows-<arch>.zip`
   - macOS：`ClashHub-<版本>-macos-<arch>.dmg`
   - Linux：`clashhub-<版本>-linux-<arch>.tar.gz`
   - 匹配方式：名字里同时含 OS 词与架构词（`aarch64` 与 `arm64` 视为同一个，大小写不敏感），
     再按扩展名优先级挑。挑不到就是「这个平台的发行包里没有」，不是错误重试。
4. **三种安装计划**（由系统**和文件类型**一起决定 ✓：v0.3.1 的 macOS 资产其实是应用包的 zip ✓，`open` 它只会解压 ✓）：

   ```rust
   pub enum UpdatePlan {
       ReplaceExecutable,   // Windows + zip：换掉自己再重启
       OpenDiskImage,       // macOS + dmg：打开镜像，让用户拖进「应用程序」
       Unavailable(String), // 没有本平台的资产，或 macOS 那份是 zip：说明原因，不给按钮
   }
   ```

   `Unavailable` 一律不带资产 ✓，页面就不会给一个按了必然失败的按钮 ✓。

5. **落盘分四步，任何一步失败都不动正在运行的程序**：

   ```text
   updates/<资产名>.part     下载中
   updates/<资产名>          下载完（改名）
   校验 sha256               与资产的 digest 比
   updates/ClashHub.new.exe  从 zip 里取出来
   ```

   然后才是换名：`当前 exe → 当前 exe.old`、`new → 当前 exe`。第二步失败就把 `.old` 改回来。
6. **重启交给新程序自己**：换名成功后用 `process::command_without_window` 起新程序，
   然后让 App 退出。旧进程退出后才能删 `.old`，所以删除放在下次启动（`main` 里一次尝试，失败就算了）。
7. **状态机挂在 `UpdateState` 上**：

   ```rust
   pub enum UpdateStage {
       Idle,
       Downloading { downloaded: u64, total: Option<u64> },
       Verifying,
       Installing,
       Done { version: String },
       Failed { message: String },
   }
   ```

   `checking` / `available` / `message` 保留，页面不用大改。

## 状态与数据流

```text
关于页「检查更新」
  → App::check_app_update（置 checking）
  → 线程 fetch_latest_release(repository)
  → is_newer_version(tag, CARGO_PKG_VERSION)
      → 有新版：release = 整个 release（含 assets）
      → 没有：message = 「已经是最新了（0.4.0）」
关于页「下载并安装」（只有 available 时出现）
  → App::install_app_update（stage = Downloading）
  → 线程 install(asset)：下载 → 校验 → 暂存 → 换名（仅 Windows）
  → stage = Done / Failed；Done 且 Windows 时起新程序并退出
```

## 错误与空状态

- 网络/API 错：仍是一句话「没查到新版本（可能没有网，或仓库里还没有发布）」，与现在一致。
- 没有本平台资产：`Unavailable`，一句话说明 + releases 页按钮。
- 没有 digest：照装，但结果里写明「这个版本没有校验和可对」，不说「已校验」。
- digest 对不上：删掉下载的文件，报「下载的文件与发布页的校验和不一致」。
- 换名失败（目录不可写、被杀毒软件占着）：把 `.old` 改回来，报路径与原始错误。

## 测试策略

- 选资产、digest、抽取、换名/回滚、清理：纯文件级单元测试，不依赖网络与真程序。
- 真实下载走 `#[ignore]` 手动测试，跑一次证明资产名与 digest 对得上真 GitHub；
  手动测试**不替换**正在运行的程序，替换逻辑由文件级测试覆盖。
- 界面：本机真机点一次（程序还在 0.4.0、release 还是 0.3.1，会走「已经是最新了」这条）。

## 真机验证（2026-12-14）

本机 Windows，对着真实发布仓库跑手动测试 `a_real_release_can_be_downloaded_and_checked_on_this_computer`
（`cargo test a_real_release_can_be_downloaded -- --ignored --nocapture`）：

```text
tag: v0.3.1
platform: TargetPlatform { os: "windows", arch: "x86_64" }, plan: ReplaceExecutable
asset: ClashHub-0.3.1-windows-x86_64.zip (14168902 bytes)
digest: Some("sha256:2c6d9e242a53ff51dfbaf96180e45372e77f89c1bd31ca762c6ae7b9babb40f3")
downloaded: C:\Users\canto\AppData\Roaming\clashhub\updates\ClashHub-0.3.1-windows-x86_64.zip (14168902 bytes), verified: true
test result: ok. 1 passed; 0 failed; ... finished in 2.15s
```

- 走的是真仓库 ✓、真资产名 ✓、真下载 ✓、真 SHA-256 ✓：`verified: true` 不是自己说的 ✓，
  是 `ring::digest` 对发布页 `digest` 比出来的 ✓。
- 文件大小 14168902 与 release 里的 `size` 相同 ✓，说明下来的就是发布的那个文件 ✓。
- 这条测试**不替换**正在运行的程序 ✓（只调 `download_and_check` ✓），替换那一步由文件级测试覆盖 ✓。
- 界面这一侧本机也有据此的观察 ✓：「检查更新」在修之前显示「没查到新版本（可能没有网，或仓库里还没有发布）」✓，
  那正是 `clashhub/clashhub` 返回 404 的结果 ✓；修完之后要等一次 release 构建再重跑程序才看得到新文案 ✓，
  **这条界面验证本轮没做** ✓。

## 已知限制

- macOS 不原地更新（签名），只下 dmg 并打开镜像。
- Linux 目前没有发布产物，因此没有安装路径。
- 程序目录不可写时升级会失败（例如装在 Program Files 又没有管理员权限）。
