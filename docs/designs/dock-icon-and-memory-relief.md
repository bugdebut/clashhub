# 静默启动不显示 Dock 图标与关窗归还内存：设计

## 启动时的激活策略

```
main()
  ├─ migrate_data_dir()
  ├─ silent_start = ApplicationSettings::silent_launch_before_start()   // macOS：只读 application.yaml
  ├─ runner = application().with_assets(AppAssets)
  │     └─ macOS 且 silent_start → runner.with_windowing(WindowingRequest::Headless)
  │           （gpui-fast macOS：建平台即 activation_policy = Accessory，
  │             NSApp.run 之前就 setActivationPolicy: Accessory，启动期不注册 Dock）
  └─ runner.run(|cx| init(cx))
        ├─ tray::install(cx) → tray_ready
        ├─ 浮窗按设置打开
        └─ if !silent_launch(cx) || !tray_ready → tray::open_main_window(cx)
              └─ show_in_dock(cx)：Regular + activate(true)，Dock 图标回来
主窗口关闭 on_window_closed → hide_from_dock(cx)：Accessory，Dock 图标消失（原行为）
```

- `with_windowing(Headless)` 在 macOS 只影响激活策略（官方注释：macOS 上 headless 即
  Accessory、无 Dock 图标与菜单栏）；平台的 `headless` 仍是 false，窗口、绘制、事件都正常。
- 读设置只发生一次文件读：`silent_launch_at(path)` 复用 `from_yaml_and_path(DEFAULT_CONFIG_YAML, path)`，
  与 `init(cx)` 完全同一套默认值与覆盖合并；读不了/格式坏 → 默认 false（普通启动）。
- 托盘装不上时照常开主窗口，避免 Accessory + 无窗口 + 无托盘。

## 关窗后的内存归还

```
on_window_closed(主窗口)
  → stop_window_readers / forget_window_caches
  → memory::give_back_later()
        500 ms 后  give_back(): mi_collect(true) + malloc_zone_pressure_relief(null, 0)
        3.5 s 后  give_back(): 同上
```

- `mi_collect(true)`：mimalloc（Rust 全局分配器）把空闲段还给系统。
- `malloc_zone_pressure_relief(NULL, 0)`（仅 macOS）：让系统 malloc 的所有区尽量释放可回收页
  （CoreText、AppKit、CA 等 C 侧缓存）；返回值为归还字节数，这里不保存。
- 两个调用都在原有的后台线程里，不阻塞主线程；`give_back()` 的公开签名不变，测试仍兼容。

## 错误与空状态

- 配置文件不存在或损坏：启动视为 `silent-launch = false`（会显示主窗口），不会无界面隐藏。
- 关闭主窗口的清理失败路径沿用原逻辑（各 `forget` 不失败，`mi_collect` / 压力释放无失败返回）。
- 静默启动时托盘创建失败：主窗口打开，Dock 图标由 `show_in_dock` 放回。

## 测试策略

- `application_config::tests`：`silent_launch_at` 对 true / false / 缺失文件 / 损坏 YAML 的答案；
  默认配置是 false。
- `memory::tests::the_free_memory_can_be_given_back` 保留（调用新调用后不崩）。
- 实机：`CGEvent` 右键点状态栏图标 → 点「显示主窗口」；`AXUIElement` 按主窗口关闭按钮；
  每步采 `footprint`、`ps -o rss`、`vmmap --summary`（IOAccelerator / IOSurface / footprint）、
  `lsappinfo` 的 `ApplicationType`；关窗后按 1 / 3 / 6 / 9 秒采点，和旧版同场景数据对照。
