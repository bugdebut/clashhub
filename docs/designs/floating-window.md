# 设计：状态浮窗与菜单栏测速

## 浮窗

### 模块

| 地方 | 做什么 |
|---|---|
| `src/floating_window.rs` | 浮窗本身：开、关、开到哪、画什么、怎么拖 |
| `src/features/application_config/mod.rs` | 三个设置项：开关、透明度、位置 |
| `src/pages/settings/application_settings.rs` | 「显示」分组里的开关与透明度 |
| `src/tray.rs` | 托盘菜单里多一项「状态浮窗」，点了开或关 |
| `src/main.rs` | 启动时按设置把浮窗开出来 |

### 数据

浮窗画的东西都是现成的：

- 评分来自 `CleanIpState` 的报告（`cleanip_report::score_with_grade` 画评分与等级 ✓）；
- 上下行速度来自 `StatsReader` 的最后一个流量样本（`core_charts::format_bytes` ✓）。

内核每秒来一个样本，程序每秒 `cx.refresh_windows()` 一次 ✓，所以浮窗跟着重画，
和面板是同一套办法 ✓。

### 窗口

- `WindowKind::PopUp`：Windows 上这一种窗口 gpui 给的是 `WS_EX_TOOLWINDOW |
  WS_EX_TOPMOST` ✓，置顶是白拿的；macOS 上要把窗口的层级抬到浮动层（平台代码 ✓）。
- 背景透明（`WindowBackgroundAppearance::Transparent` ✓），标题栏没有 ✓。
- 不抢焦点：开的时候不要焦点 ✓。

### 拖动

不用系统的拖动（`start_window_move`）：系统的拖动会把鼠标事件吃掉，双击就
识别不出来了 ✓。

自己做：按下时记下光标的位置与窗口的位置，之后每隔 16 毫秒问一次光标在哪，
窗口就跟着挪 ✓。

- Windows：`GetCursorPos` 与 `SetWindowPos` ✓（`windows` crate 已经是直接依赖 ✓）。
  窗口的句柄用 `FindWindowW` 按浮窗自己的标题找 ✓（标题是唯一的 ✓）。
- macOS：`NSEvent.mouseLocation` 与 `NSWindow.setFrameOrigin` ✓
  （`objc2-app-kit`，锁文件里已有 ✓）。

拖完把位置写进程序配置 ✓（`floating-window-x` 与 `floating-window-y` ✓），
下次开浮窗回到原处 ✓。

### 双击

这一版框架的鼠标事件里没有点击的次数 ✓，所以浮窗自己数 ✓：两次按下之间不超过
400 毫秒 ✓、位置相差不超过 8 个像素 ✓，算一次双击 ✓；双击打开主窗口 ✓
（和点托盘图标同一套 ✓）。

### 透明度

`floating-window-opacity` 是 40 到 100 ✓，默认 85 ✓。它改的是浮窗背景色的
透明度 ✓：文字也跟着一起淡 ✓。

## 菜单栏的测速

### 为什么不是文字

菜单栏的状态项只有一行标题 ✓，两行字放不进去 ✓。所以速度画成**图标的一部分** ✓：
图标加上两行速度合成一张图 ✓，交给托盘库 ✓。

Windows 托盘图标旁没有文字位 ✓，所以 Windows 不做 ✓，速度由浮窗承担 ✓。

### 字怎么画

用系统的字体文件画 ✓：`ttf-parser` 读出字形轮廓 ✓，`tiny-skia` 把轮廓填成
像素 ✓，再和图标合在一起 ✓（见 ADR 0043 ✓）。

字体取系统自带的那个 ✓（macOS 的 Arial ✓、Windows 的 Arial ✓）；读不到就换一个 ✓，
都没有就不画速度 ✓，菜单栏还是那个图标 ✓。

不用 AppKit 画字 ✓：那样只能在 macOS 上编、也只能在 macOS 上验 ✓；纯 Rust 的画法
在每个系统上都能编 ✓，Windows 上也能把那张图看个明白 ✓。

合成图是模板图 ✓（只有黑与透明度 ✓），所以跟着菜单栏的明暗反色 ✓。

### 格式

两行：上行与下行 ✓，单位和状态栏一样 ✓（`format_bytes` ✓），
但菜单栏窄，所以不带「上传」「下载」两个字 ✓，用箭头说方向 ✓。
