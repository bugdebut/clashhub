# 设计：GPUI Kit 组件与 Mihomo 配置数据流

## UI 组件边界

- `page.mihomo`：Settings 包含全局、DNS、TUN、NTP 四个 SettingPage。SettingGroup 使用 Outline GroupBox 变体分区，每个分区由一个 Form 布局字段；宽屏两列、窄屏一列，Textarea 跨全部列。
- 普通字符串使用 Input；布尔值使用 Switch；枚举使用 Dropdown；数组使用 Textarea，一行一项；数值使用 InputGroup、InputGroupInput 和加减 InputGroupButton，避免手写边框、按钮和原生 NumberInput 的焦点问题。
- Settings 拥有唯一滚动区域，不再叠加手写 ScrollHandle、overflow 和 scrollbar。字段实体使用稳定 keyed state，配置更新不重建滚动所有者。
- Dashboard、初始化、Projects/Tasks 使用 GroupBox；下载进度使用 Progress；空状态使用 Empty；内核管理使用 Settings/Form；Release 使用 Window Dialog 与 Accordion。Accordion 的展开索引由 `SettingsState.release_open` 持有，`on_toggle_click` 更新状态后按索引渲染版本说明。Shell 的 Div 只负责布局。
- 所有图标经 `Icon::new(IconName)`。主程序使用 `gpui_kit::assets::{Assets, icon_assets}` 注册默认和额外资源，移除直接 `gpui-kit-assets` 依赖。

## 配置模型

`src/config/default.yaml` 保持 `application` 与顶层 Mihomo 字段结构；`application` 供程序配置使用，其余 `allow-lan`、`dns`、`tun`、`ntp` 等字段与 mihomo 配置结构一致。配置元数据从 YAML Value 递归生成，分类由顶层键决定，嵌套映射形成 GroupBox。字段路径使用点号，例如 `dns.fallback-filter.geoip`。

字段类型包括布尔、字符串、数字、字符串数组、数字数组和多行字符串。数组编辑时忽略空行，序列化回 YAML 时保留字符串/数字元素类型。枚举和数值范围由路径元数据指定。

## 保存与运行时配置

`MihomoSettings` 保存默认树、当前有效树、字段元数据、覆盖文件路径及可见错误状态。应用数据目录复用现有平台路径，覆盖文件为 `settings.yaml`，直接保存顶层稀疏覆盖；旧 `mihomo.root` 文件仍可读并在下一次保存时迁移。

setter 更新有效树后重新计算稀疏覆盖并原子保存。Switch、Dropdown、数值和 reset 立即保存；文本/逐行数组输入经过 350ms 防抖保存，避免每个按键同步写盘。保存失败不回滚内存修改，页面显示错误。reset 恢复默认并写入空覆盖。启动时文件不存在则使用默认；读取或解析失败则回退默认并显示警告，不立即改写原文件。程序配置另见 `performance-app-config-markdown.md`。

运行时配置通过递归深合并默认树与自定义树生成：映射逐键合并，标量和数组整体替换。之后递归移除 null、空字符串、空数组和空映射；false 与 0 必须保留。UI 仍基于未清理的有效树显示全部 schema 字段，因此空项可继续编辑。对外提供 runtime Value/YAML 供未来内核启动使用。

## 错误与安全

- 嵌入默认 YAML 无效属于开发错误，启动时明确报错。
- 自定义文件读写/解析错误在 Mihomo 页面显示，不记录配置内容。
- 写文件先创建应用目录，再写同目录临时文件并 rename；Unix 下设置 0600，避免其他用户读取 secret 或 TLS 私钥。
- Release 下载、初始化失败和空状态沿用现有可见反馈。

## 测试策略

- 单元测试覆盖四类 schema、枚举/数组类型、覆盖 diff、深合并、空值递归清理、false/0 保留、原子保存重载、损坏文件回退和 reset。
- UI 编译验证 Settings/Form/GroupBox/InputGroup/Textarea/Dialog/Accordion 的真实 API。
- 实际运行验证逐行数组编辑、自动保存后重启、四类导航、滚动条拖动与滚轮、缩放、恢复默认、Release 弹窗、下载进度和深浅色图标。
- 自动测试不触发真实内核下载，不把机器专属配置写入仓库。
