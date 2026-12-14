# 0041 界面引擎换用 GPUI Fast，分配器换用 mimalloc

- 状态：已采用（2026-12-08）
- 关联：`docs/plans/gpui-fast-and-mimalloc.md`、`docs/designs/gpui-fast-and-mimalloc.md`

## 背景
用户要求降低程序的资源占用。`gpui-kit 0.12.0` 同时带两套界面引擎：默认的 `gpui-pre 0.3.15`，和 `gpui-fast 0.1.20`（渲染与布局的优化版）。程序每帧都要分配和释放大量小对象，系统分配器在多线程下容易留下碎片。

## 候选方案
1. 只加 mimalloc，引擎不动。
2. 换 `gpui-fast` 并加 mimalloc。
3. 用 jemalloc 代替 mimalloc。

## 决策
采用方案 2：`gpui-kit` 的正常依赖与开发依赖都关掉默认特性、显式启用 `gpui-fast`；`mimalloc 0.1` 作全局分配器。

## 理由
- 用户点名这两项。
- 程序代码全部经 `gpui_kit::*` 使用界面库，没有直接引用 `gpui_pre`，换引擎不需要改业务代码。
- 两套引擎由同一个 kit 维护，版本一起走。

## 后果
- 渲染、事件与调度由另一套实现承担，页面行为可能有细微差异，需要重新目视确认。
- `libmimalloc-sys` 带一段 C 代码，构建时间变长；macOS 目标未在本机验证。
- 许可证：gpui-fast 为 Apache-2.0，mimalloc 为 MIT。
- **宿主要提供 Windows 应用程序清单。** gpui-kit 给 gpui-fast 开了 `windows-manifest-provided-by-host`：没有清单时 Windows 加载旧版通用控件，程序在启动前就报「无法定位程序输入点 TaskDialogIndirect」。清单由 `build.rs` 嵌进可执行文件（`src/icon/windows/app.manifest.xml`，内容与 gpui-fast 自带的一致）。换回 gpui-pre 时要把清单去掉：那一套自己嵌一份，两份会冲突。

**后续（2026-12-15）：** gpui-kit 1.0.0 起 `gpui-fast` 特性不再打开 `windows-manifest-provided-by-host`，只用 GPUI Fast 的构建由 GPUI Fast 自己嵌一份与上述内容相同的清单；宿主清单已经从 `build.rs` 去掉，见 ADR 0048。

## 实测（2026-12-08）

同一条件：debug 构建、程序启动 60 秒、内核在跑、没有人操作界面。

| 构建 | 工作集 | 提交内存 | 常驻私有 | 空闲 20 秒的 CPU |
| --- | --- | --- | --- | --- |
| gpui-pre + 系统分配器 | 102.8 MB | 63.9 MB | 50.0 MB | 1.4% |
| gpui-fast + 系统分配器 | 112.6 MB | 73.3 MB | 60.4 MB | 未测 |
| gpui-fast + mimalloc | 124 MB | 121 MB | 未测 | 1.7% |

**这两项在这个程序上没有带来可测的收益，代价是内存**：工作集多约 21 MB（+21%），提交内存多约 57 MB（+89%），空闲 CPU 没有变好。mimalloc 把释放的内存留在自己的页里等着复用，不急着还给系统；`MIMALLOC_ARENA_EAGER_COMMIT=0` 和 `MIMALLOC_PURGE_DELAY=0` 没有改善（118 MB / 127 MB）。

用户决定两项都保留（2026-12-08）。若之后要省内存：先去掉 mimalloc（省约 46 MB 提交内存），再换回 gpui-pre（再省约 10 MB 工作集）。

## 回退
`Cargo.toml` 里去掉 `default-features = false` 与 `gpui-fast`（回到默认的 `gpui-pre`），删掉 `mimalloc` 依赖和 `src/main.rs` 里的 `#[global_allocator]`；没有数据迁移。
