# 主窗口大小按屏幕计算，并记住用户调过的大小

## 规划

**目标**

1. 主窗口第一次打开时，大小按当前屏幕计算：宽高各取屏幕的 80%，不超过 1600×1000，
   不小于 720×640（屏幕比这还小就按屏幕算），居中。
2. 用户调过窗口大小后，下次打开用记住的大小（写进程序配置 `application.yaml`）；
   屏幕比记住的大小还小时按屏幕缩小。

**根因**

`tray.rs` 的 `window_options()` 只设了图标和 `window_min_size`，`window_bounds` 留空，
窗口用 GPUI 的默认尺寸；程序也没有保存过窗口大小。

**不做的事**

- 不记住窗口位置和最大化状态，只记大小。
- 不改最小尺寸 720×640。

**验收标准**

1. 纯函数 `initial_window_size(display, saved)` 的单测覆盖：1920×1080 → 1536×864；
   3840×2160 → 1600×1000（封顶）；1280×720 → 1024×640（高度补到最小尺寸 640）；
   1024×600 → 1024×600（屏幕比最小尺寸还小，按屏幕算）；记住的大小超过屏幕时按屏幕算。
2. 窗口大小写进 `application.yaml`（`window-width`、`window-height`），重启后生效。
3. 四道门禁通过。

**涉及范围**

- `src/tray.rs`（`window_options`、记住大小、关闭/退出时保存）
- `src/features/application_config/mod.rs`、`src/config/default.yaml`（两个配置键）
- 没有页面 ID 变化

**风险**

- 调整窗口大小时会连续触发 `observe_window_bounds`，不能每次都写文件：只在内存里记，
  窗口关闭或程序退出时写一次。
- 设置页的字段是显式列出的，新加的键不会出现在设置页。
- 手动验证要跑真的程序。

## 结果（2026-12-06，Windows x86_64）

- 新增测试 6 个，先确认失败再实现：`src/tray.rs` 的四个（80%、封顶、最小尺寸与屏幕更小、
  记住的大小）和 `src/features/application_config/mod.rs` 的两个（默认不记住、两边都有才算记住）
  ——全部通过。
- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`（615 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 未验证：不同屏幕上的首次打开大小、调整后重启是否记住（要跑真的程序）。
