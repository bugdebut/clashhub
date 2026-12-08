# 换用 GPUI Fast 引擎并加入 mimalloc

## 目标
降低程序的资源占用：内存、空闲时的 CPU、每帧的开销。

## 验收标准
1. 程序用 `gpui-kit` 的 `gpui-fast` 引擎构建并运行，测试与门禁全绿。
2. 程序用 mimalloc 作全局分配器。
3. 有切换前后的内存与 CPU 数字，条件相同（同一构建类型、内核在跑）。
4. 主要页面能正常显示（由用户在界面上确认）。

## 非目标
- 不改页面的功能与交互。
- 不做 gpui-fast 内部的改动。

## 现状（切换前）
- 第一次量的基线（工作集 131 MB、私有 97 MB、空闲 CPU 3.4%）是在有人操作界面时量的，和后来的数字条件不同，不能直接比。
- 同一条件（debug、启动 60 秒、内核在跑、无人操作）下的数字见下面的「结果」。
- 慢帧：13:00–13:39 共 147 条，绘制平均 37.6 ms（16.5–90.2 ms）。
- 进入分流策略页：读库、匹配节点、写库约 400 ms（已放到后台线程）。

## 替代方案
- 只加 mimalloc，不换引擎：内存可能降，但界面引擎不变。
- 用 jemalloc 代替 mimalloc：同为高性能分配器，用户点名 mimalloc。
- 保持现状。

## 步骤
1. 写计划、设计与 ADR（0041）。
2. `Cargo.toml`：正常依赖与开发依赖都改成 `default-features = false` + `gpui-fast`（否则测试构建会同时启用两套引擎）。
3. `build.rs`：嵌 Windows 应用程序清单（`src/icon/windows/app.manifest.xml`）。没有它，gpui-fast 版在启动前报「无法定位程序输入点 TaskDialogIndirect」。
4. `src/main.rs`：`#[global_allocator]` 指向 `mimalloc::MiMalloc`。
5. 门禁：fmt、check、test、clippy。
6. 构建 debug、启动、量内存与 CPU、看日志里的慢帧。
7. 逻辑上的优化按收益排序（见设计文档）。

## 结果（同一条件：debug、启动 60 秒、内核在跑、无人操作）
| 构建 | 工作集 | 提交内存 | 空闲 CPU |
| --- | --- | --- | --- |
| gpui-pre + 系统分配器 | 102.8 MB | 63.9 MB | 1.4% |
| gpui-fast + 系统分配器 | 112.6 MB | 73.3 MB | 未测 |
| gpui-fast + mimalloc | 124 MB | 121 MB | 1.7% |

内存变多（工作集 +21%、提交 +89%），CPU 没有变好。用户决定两项都保留。

## 风险
- 两套引擎的渲染、事件与调度实现不同，页面行为可能有差异；靠门禁与用户目视确认。
- mimalloc 带一段 C 代码（`libmimalloc-sys`），构建时间变长；macOS 目标未在本机验证。
- 回退：`Cargo.toml` 改回默认特性，删掉分配器声明和 `build.rs` 里的清单。

## 许可证
- gpui-fast 0.1.20：Apache-2.0（crates.io 登记）。
- mimalloc 0.1.52：MIT（crates.io 登记）。
