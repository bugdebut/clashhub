# 设计：交互性能、程序配置与 Release Markdown

## 程序配置

`ApplicationSettings` 是独立的 GPUI Global，默认树来自 `src/config/default.yaml` 的 `application` 映射，覆盖文件为系统应用数据目录下的 `application.yaml`。覆盖文件只保存稀疏差异，读取/解析失败时回退默认并显示页面错误；写入复用 `config_support::atomic_write`，Unix 权限为 0600。

`page.settings` 使用 Settings/SettingPage/SettingGroup/Form/Field 渲染三个字段：

- `theme`：system/light/dark；system 通过 `cx.set_window_appearance(None)` 跟随系统，显式模式设置平台 appearance 覆盖并调用 `Theme::change`。
- `auto-launch`、`silent-launch`：Switch 立即保存；页面描述明确系统登录项/隐藏窗口能力尚未接入。

主菜单按钮继续切换当前显式 light/dark，同时调用 `ApplicationSettings::set_theme_mode` 写回配置。`App::render` 在配置为 system 时同步窗口 appearance，避免系统外观变化后 UI 主题停留旧值。

## 保存与性能

Mihomo 配置仍保存到 `settings.yaml`。Switch、Dropdown、数值和 reset 立即计算稀疏覆盖、原子保存并刷新窗口。Input/Textarea 的 `InputEvent::Change` 只更新内存值并递增保存 generation；350ms 防抖任务结束后写盘，并根据 generation 丢弃过期任务。保存成功或失败都会刷新一次以更新 reset/错误状态，但不会在每个按键路径同步写盘。

`Cargo.toml` 的 dev profile 设置 `opt-level = 1`，改善本地 `cargo run` 的布局、动画、Markdown 解析和滚动路径，同时保留 debug 信息与增量构建。

## Release Markdown

Release Dialog 使用 `DialogEntrance::Fade`，避免默认 SlideDown 的长位移和阴影联动。每个 Release 使用稳定的 `release-notes-{tag}` 元素 ID 创建 `TextView::markdown`，支持标题、列表、代码块、引用和链接；空说明继续显示现有提示。Accordion 折叠时面板不挂载，Markdown 仅在展开版本时参与布局。

## 测试与验证

- 配置测试：application 默认值、稀疏覆盖、重载、reset、损坏文件回退和缺少 application 段。
- Mihomo 回归：深合并、空值清理、数组解析、运行时 YAML、损坏文件回退。
- UI 编译验证 Settings/Form/Switch/Dropdown/DialogEntrance/TextView。
- 隔离 HOME 实际验证主题、程序配置、防抖保存、Release 展开与 Markdown。
- 用户验证清单覆盖连续输入、滚动、弹窗、Markdown 和主题重启。
