# 设计：订阅管理、内核更新提示与扁平 Mihomo 配置

## 内核更新提示

`core_manager::download` 公开最新 Release 查询。`core_manager` 增加版本 tag 解析与数字段比较，只处理 `v1.2.3` 风格；解析失败时不提示更新。`SettingsState.update_available` 保存线上更新版本。应用启动且内核已安装时后台查询；安装成功后重新读取本地版本并比较。内核管理页的“版本选择”旁显示“更新内核”提示，点击进入既有 Release Dialog，不新增下载流程。

## Mihomo 顶层配置

默认 YAML 的 `application` 段保持程序配置。其余字段全部位于顶层，`MihomoSettings` 的默认树是默认 YAML 去除 `application` 后的映射。`settings.yaml` 保存同一顶层结构的稀疏覆盖。读取覆盖时支持旧 `mihomo.root` 包装；保存时统一写顶层格式。运行时 YAML 继续通过默认树与覆盖树深合并并清理空项。

## 订阅模型

`features/subscription_manager` 分三层：

- `parser`：纯函数解析 `content-disposition`、`subscription-userinfo`、明文 YAML 和 Base64 YAML；Base64 解码后仍必须 YAML 解析为映射。
- `store`：`subscriptions.sqlite3` 保存订阅设置和 `subscribes/{id}.yaml` 文件名关联；每次操作打开连接，初始化 schema，删除时清理数据库和文件。
- `download`：reqwest blocking 下载文本和响应头，设置超时与文本大小上限；返回 `SubscriptionPayload` 供 store 保存。

`Subscription` 保存 id、名称、URL、User-Agent、启用状态、文件名、用量、过期时间、更新时间和错误。过期时间按 Unix 秒转换为 YYYY-MM-DD；不足 7 天且未过期时 UI 显示提示。

## 订阅页面状态

App 持有订阅数据库路径、列表、添加/更新错误和后台任务句柄。添加、更新、编辑、启停、删除都通过后台线程调用仓库，再回写 App 状态并刷新窗口。页面不直接访问 SQLite 或网络。编辑弹窗使用 GPUI Kit Dialog 与 Form/Input/Switch；卡片使用 Grid、Progress、Badge 样式和 ContextMenu。

## 错误与边界

- URL 为空、网络失败、响应非 UTF-8、文本超限、Base64 非法、YAML 非映射均显示错误。
- 添加成功后清空输入框；更新失败保留原订阅元数据并显示卡片错误。
- 删除订阅弹确认对话框；确认后删除 SQLite 记录和本地 YAML 文件。
- 本任务不选择当前订阅、不重启 mihomo。

## 测试

纯函数测试覆盖响应头解析、Base64/明文/非法格式、时间格式化和版本比较。SQLite 测试覆盖初始化、增删改查、唯一文件名和文件清理。回归测试覆盖旧 `mihomo.root` 迁移、顶层保存和现有 Mihomo 配置行为。
