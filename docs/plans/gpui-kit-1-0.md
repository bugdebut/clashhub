# GPUI Kit 升到 1.0.0

## 规划

**为什么**

GPUI Kit 1.0.0（2026-12-14 发布，第一个稳定版）是 0.13.0 之后的 major 版本：从 1.0 起 Kit 自己的公开
API 按语义化版本承诺，1.x 不再破坏；默认后端从 `gpui-pre` 快照换成官方独立 GPUI 0.3.0（`gpui-pre`
特性名保留）；可选的 GPUI Fast 后端起升到 0.1.23；另有 `IconName` 变 `#[non_exhaustive]`、
`Colorize::mix` 权重修正、`Sheet::title` 要 `'static`、GPUI Shell `set_props` 回滚、若干组件行为变化
与 Windows 清单内嵌方式变化。用户要求把 gpui-kit 更新到 1.0.0。

**目标**

`gpui-kit` 从 `0.13.0` 升到 `1.0.0`（正式依赖与开发依赖同版本），四道门禁全绿，依赖树里
`gpui-kit` 与 `gpui-component` 各只有一份，构建出 macOS 应用包，并处理 1.0.0 对项目实际有影响的
破坏性改动（Windows 宿主清单）。

**不做的事**

- 不换界面引擎特性：仍是 `default-features = false` + `gpui-fast`、`component`、`assets`、`x11`、
  `web-threads`、`profiler`（开发依赖多 `test-support`）；不开默认的 `gpui-pre`，不引入官方 GPUI。
- 不手动升级别的依赖（由 cargo 重新解析）；不改工具链渠道（`rust-toolchain.toml` 的 stable）。
- 不改页面与区域 ID，不动 `docs/ui-map.md` 与 `ui-regions.json`。
- 不改业务代码；需要改的只有 `build.rs` 的 Windows 清单嵌入（见下）。

**验收标准**

1. `Cargo.toml` 两处 `gpui-kit = "1.0.0"`，lockfile 更新。
2. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 通过。
3. `cargo tree -i gpui-kit`、`cargo tree -i gpui-component` 各只有一份 1.0.0；
   `cargo tree -i gpui-pre` 找不到；`cargo tree -i gpui` 无输出。
4. 1.0.0 的破坏性改动逐条核对（见下）。
5. `scripts/build-macos-app.sh` 产出 `dist/ClashHub.app` 与 dmg；装到本机跑起来只留浮窗与菜单栏测速时
   内存回到后台基线（25–27 MB）。
6. Windows 构建不被重复 MANIFEST 资源挡住（本机不能交叉编译，由 CI 五平台验证）。

**1.0.0 的破坏性改动与项目的关系（按官方 1.0.0 发布说明逐条核对）**

| 改动 | 项目是否受影响 |
|---|---|
| 默认后端换成官方 GPUI 0.3.0（`gpui-pre` 特性名保留、选中的是官方 crate）；直接依赖 `gpui-pre` 的应用要改；为 `gpui-pre` 编的 HTTP 客户端（`gpui-pre-reqwest-client`）不实现官方 `HttpClient` | 否：项目 `default-features = false`，只用 `gpui-fast`，不直接依赖 `gpui-pre`，也不用 GPUI 的 `HttpClient`（网络在后台线程用 reqwest）；`cargo tree -i gpui-pre` 找不到、`cargo tree -i gpui` 无输出 |
| `IconName` 变成 `#[non_exhaustive]`（新增 `WholeWord`），穷举 `match` 要通配臂 | 否：编译通过，项目没有穷举它的 `match` |
| GPUI Kit Assets 的图标数据要 `bundled` 特性（默认开，`gpui-kit` 的 `assets` 特性会打开它） | 否：项目用 `gpui-kit` 的 `assets` 特性，不直接用 `gpui-kit-assets` |
| `Colorize::mix` 改成对四个通道都以 `other` 为权重 | 否：项目没有调用 `.mix(` |
| `Sheet::title` 改收 `'static` | 否：项目不用 `Sheet` |
| GPUI Shell `set_props` 回滚不再撤回对嵌套对象的原地修改 | 否：项目不用 `gpui_shell`，有自己的 `src/ui/shell.rs` |
| 只读/禁用的输入框会清撤销与重做历史，不再记录程序化修改 | 行为变化，编译不变；项目输入框沿用，可接受 |
| 单行输入框里粘贴多行时每个换行折成一个空格（原来是拼起来） | 行为变化；对项目是更合理的行为，不改代码 |
| 键盘移焦时滚动区（`ScrollBounce`、`VirtualList`、组件滚动区）只滚到刚好露出焦点控件，没有关闭开关 | 行为变化；只影响视觉，页面渲染测试通过，目视未运行（本机无截屏权限） |
| `InputBase` 设了 `semantic_owner` 时默认只做展示（不额外加外层无障碍文本节点） | 无障碍；项目未设 `semantic_owner`，无影响 |
| `SidebarMenu::children` / `SidebarMenuItem::children` 改成追加而不是替换 | 否：`src/ui/sidebar.rs` 每个菜单项只调一次 `children`（第 49、60 行），结果相同；`the_sidebar_lists_the_pages` 通过 |
| TextView 行内图片默认贴基线而不是居中 | 项目只有 `release_modal.rs` 的 `TextView::markdown`；行内图片目视未运行 |
| Windows：只用 GPUI Fast 构建的应用现在由 GPUI Fast 自己嵌 Windows 清单（通用控件 6.0、DPI 感知）；宿主自己嵌的需要打开 `windows-manifest-provided-by-host`（0.1.23 把它从 `gpui-fast` 挪到 `gpui-fast-platform`） | **是**：1.0.0 的 `gpui-fast` 特性不再替宿主打开它，而项目 `build.rs` 一直自己嵌 `src/icon/windows/app.manifest.xml` → 两份相同的 MANIFEST（都是资源 ID 1）会在 Windows 链接时报重复资源。修法见设计：删掉宿主那份，交给 GPUI Fast 自己嵌 |

**影响面**

- 依赖树：gpui-kit / gpui-base / gpui-component / gpui-component-macros / gpui-kit-assets 0.13.0 → 1.0.0；
  gpui-fast 及 apple/macos/platform/d3d11/linux/web/wgpu/ios/scheduler/macros/windows 0.1.22 → 0.1.23；
  gpui-pre-macros 仍是 0.3.16；锁文件里新增官方 GPUI 系（`gpui` / `gpui_platform*` 0.3.0）等条目 —— 它们
  只给可选的 `gpui-pre` 特性解析，项目不启用，实际依赖树没有它们。
- 代码：`build.rs` 不再嵌清单；删掉 `src/icon/windows/app.manifest.xml`；业务代码一行未改。
- 行为：组件小版本的行为变化（见上表）靠 824 条测试与页面渲染测试兜底；视觉差异要靠目视。
- 构建：首次 release 构建要编整棵新 UI 依赖树并做整包 LTO；Windows 侧清单改由 `gpui-fast-windows`
  的 `embed-resource` 嵌，项目 `build.rs` 只嵌图标。

**替代方案**

- 留在 0.13.0：不升没有风险，但用户要求升级，也拿不到 1.0 的稳定 API 承诺。
- 1.0.0 改成默认的官方 GPUI 后端：要改回 ADR 0041 的结论（性能和内存都更差），不做。
- 保留宿主清单、额外直接依赖 `gpui-fast-platform` 打开 `windows-manifest-provided-by-host`：会打破
  「只用 `gpui-kit` 门面」的边界，也只为了嵌一份与 GPUI Fast 自带逐字节相同的清单，不做。

**风险**

- 组件行为变化（输入框撤销、滚动到焦点、TextView 基线、无障碍节点）编译看不出来；页面渲染测试能挡
  一部分，视觉要看页面——本机没有截屏权限，目视未运行。
- Windows 清单改由框架嵌：本机不能交叉编译，只能等推送后 CI 的 `windows-latest` 与 `windows-11-arm`
  确认；清单内容与原来逐字节一致（已 diff）。
- 许可证仍是 Apache-2.0；锁文件多了官方 GPUI 系条目（不启用）。
- 1.0.0 的 `gpui-fast` 特性没有转发清单开关，将来若框架改变默认，Windows 构建会第一时间在 CI 暴露。

**版本策略与回退**

`gpui-kit = "1.0.0"`（正式依赖与开发依赖同版本，特性列表不变）。回退：`Cargo.toml` 两处改回
`"0.13.0"` 并 `cargo update -p gpui-kit --precise 0.13.0`，`git checkout` 恢复 `build.rs` 与
`src/icon/windows/app.manifest.xml`；没有数据迁移。

## 结果（2026-12-15，macOS arm64，rustc 1.100.1，stable-aarch64-apple-darwin）

- `Cargo.toml` 两处 `gpui-kit = "1.0.0"`；`cargo update -p gpui-kit` 更新 lockfile：gpui-kit / gpui-base /
  gpui-component / gpui-component-macros / gpui-kit-assets 1.0.0，gpui-fast 系全部 0.1.23，gpui-pre-macros
  0.3.16；锁文件新增 `gpui` / `gpui_platform*` 0.3.0、zbus、zed-font-kit、xkbcommon 等条目（默认后端的
  可选解析）。`cargo tree -i gpui-pre` 报找不到；`cargo tree -i gpui` 输出 nothing to print；
  `cargo tree -i gpui-kit` 与 `-i gpui-component` 各只有一份 1.0.0。
- 代码改动：`build.rs` 去掉 `set_manifest_file` 与对应的 rerun-if-changed，注释写明清单由 GPUI Fast
  自己嵌（ADR 0048）；删除 `src/icon/windows/app.manifest.xml`（与 gpui-fast-windows 0.1.23 的
  `resources/gpui.manifest.xml` 逐字节相同，已 diff）；**业务代码一行未改**，`src/main.rs` 的改动属于
  同一次提交里的内存优化（见 `docs/plans/menu-bar-speed-floating-memory.md`，与升级无关）。
- 门禁（升级后、改 `build.rs` 之前与之后各跑一次）：`scripts/check.sh` 四道退出码都是 0，末尾「四道检查
  都过了」；`cargo test` **824 通过 / 0 失败 / 2 忽略**（改动前是 824/0/2）。
- release 包：`scripts/build-macos-app.sh` 产出 `dist/ClashHub.app` 与 `dist/ClashHub-0.4.0-macos-arm64.dmg`；
  改 `build.rs` 与 `src/main.rs` 后增量重建 2 分 24 秒。
- 运行验证：原子替换 `/Applications/ClashHub.app` 的二进制 + 临时签名 + `open`；日志写出
  「程序启动（版本 0.4.0）」；`wins.swift` 看到浮窗 `layer=21 bounds=128x46`；只开菜单栏测速与浮窗的
  静默常驻内存 25–27 MB（见内存任务的实测表）；内核服务进程（pid 44193）全程未动。
- 未验证：Windows 构建（本机不能交叉编译，等 CI 五平台结果）；页面目视与面板开合（本机没有屏幕录制/
  辅助功能权限）；1.0.0 下没有重做「主窗口开→关→残留」复测。
