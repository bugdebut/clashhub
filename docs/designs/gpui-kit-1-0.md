# 设计：GPUI Kit 1.0.0

## 变更点

- `Cargo.toml`：`[dependencies]` 与 `[dev-dependencies]` 的 `gpui-kit` 都改成 `"1.0.0"`，特性列表不变
  （`gpui-fast`、`component`、`assets`、`x11`、`web-threads`、`profiler`；开发依赖多 `test-support`）。
- `Cargo.lock`：由 cargo 重新解析。
- `build.rs`：不再嵌 Windows 应用程序清单，只嵌图标。
- 删除 `src/icon/windows/app.manifest.xml`。
- 业务代码、页面、区域 ID 均不改。

## Windows 清单

1.0.0 的 `gpui-fast` 特性不再打开 `windows-manifest-provided-by-host`（只有 `gpui-pre` 特性还开着它），
而 `gpui-fast-platform 0.1.23` 在 Windows 上打开 `gpui-fast-windows` 的默认特性（含
`windows-manifest`），除非宿主声明由自己提供，否则它用 `embed-resource` 嵌自己的
`resources/gpui.manifest.xml`（资源 ID 1、类型 MANIFEST）。

项目原来因为 0.13.0 的 `gpui-fast` 特性开着那个开关，在 `build.rs` 用 `winres` 嵌了自己那份副本。
两份清单内容逐字节相同（通用控件 6.0、PerMonitorV2、SegmentHeap、asInvoker、Windows 10），同时嵌会
在链接时撞重复资源，所以：

- `build.rs` 的 `embed_icon` 只留 `set_icon`，去掉 `set_manifest_file` 与对应的 `rerun-if-changed`；
- 清单交给 GPUI Fast 自己嵌，效果与原来一致；
- 不再引用的清单文件删掉。

不选「直接依赖 `gpui-fast-platform` 打开 `windows-manifest-provided-by-host`」：那要在 `Cargo.toml` 里
绕过 `gpui-kit` 门面写一个没人 `use` 的依赖，而且只是为了把同一份清单的嵌入方从框架挪回宿主。

## 边界

UI 框架仍然只在 `src/ui/`、`src/pages/`、`src/tray.rs`、`src/panel.rs`、`src/app.rs` 使用，程序代码
只用 `gpui_kit::*`；这次升级没有引入对 `gpui-fast` 或 `gpui-pre` / 官方 `gpui` 的直接依赖。

## 数据流与状态

不变：主窗口、面板的开窗仍是 0.13 起的异步任务与「正在打开」标记；`#[gpui_kit::test]` 与
`TestAppContext` 的用法不变；没有数据迁移。

## 错误与空状态

不变。开窗失败、测试失败路径与升级前一致。

## 测试策略

- 门禁：`scripts/check.sh`（`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`）。
- 依赖树：`cargo tree -i gpui-kit`、`cargo tree -i gpui-component`（各一份 1.0.0）、
  `cargo tree -i gpui-pre`（找不到）、`cargo tree -i gpui`（无输出）。
- 页面渲染测试（`src/pages/render_tests.rs`）在无屏幕窗口里画页面并模拟点击，挡住组件行为变化；
  含 `the_sidebar_lists_the_pages`（`children` 改追加后仍列出全部导航）。
- release 构建 `scripts/build-macos-app.sh`，原子安装后启动看日志、浮窗与后台内存。
- Windows 清单改动验证靠 CI 的 `windows-latest` 与 `windows-11-arm`（本机不能交叉编译）。
