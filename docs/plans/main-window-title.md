# 计划：主窗口的标题显示程序名称

## 目标

1. 主窗口在系统里的窗口标题是程序名称（`ClashHub`），不再是空的。
2. 不改窗口外观、不改区域 ID、不动布局。

## 现象与证据

枚举程序的窗口时，主窗口的标题是空的：

```text
hwnd=198182 class=G title= rect=186,92,1735,942      ← 主窗口，title 为空
hwnd=26807774 class=G title=C rect=1792,896,1920,942  ← 流量浮窗，title=C
```

`window` 的标题是系统用来称呼这个窗口的东西：任务栏上的名字、窗口切换器里的名字、
读屏软件读出来的名字。为空时这些地方就没有名字。

## 根因

- `src/tray.rs` 的 `window_options` 只设了 `icon` / `window_bounds` / `window_min_size`，
  其余走 `WindowOptions::default()`。
- 那个默认值里 `titlebar` 是 `Some(TitlebarOptions { title: None, .. })`，
  所以标题一直是 `None`。
- 界面左上角看到的「ClashHub」是程序自己画的（`src/ui/main_menu.rs`），不是窗口标题。
- 旁边的流量浮窗早就设了标题（`floating_window::WINDOW_TITLE`），主窗口漏了。

## 影响的页面 / 区域

- `shell.root`（主窗口本身）：只改窗口的系统标题，页面内容不动。
- 不改导航、不改 `page.*`。

## 影响的模块

- `src/tray.rs`：`window_options` 里补 `titlebar`，标题取程序名称。

## 验收标准

1. 主窗口的 `GetWindowText` 是 `ClashHub`（改之前是空）。
2. 界面外观与布局不变（截图对比）。
3. 门禁通过：`scripts/check.ps1`（fmt / check / test / clippy -D warnings）。

## 测试

- 代码层面没有可断言的逻辑（只是一处窗口选项），因此靠真机：
  `GetWindowTextW` 读标题 + 截图看外观。

## 风险

- **标题栏可能重复显示名字**：窗口已经用系统的标题栏样式（有一排最小化/最大化/关闭），
  设了标题之后系统可能在标题栏左侧画出「ClashHub」，而程序内部又画了一个。
  真机截图看：如果重复，就只保留系统标题、把程序内部那处留着（它在侧栏上方，位置不同）；
  如果看着别扭再决定下一步，不盲改。
