# 设计：订阅弹窗稳定性、加载反馈与订阅设置

## 弹窗状态流

编辑/删除目标保存在 `SubscriptionListState.edit_target` / `delete_target`。页面渲染时只使用当前 `&App` 中已经克隆出的目标对象调用 `open_edit_dialog` / `open_delete_dialog`，弹窗打开路径不再通过 Root 反查并读取 App 实体，避免“App 正在更新时又读取 App”的 GPUI panic。

弹窗按钮先更新 App 状态，将对应 `*_dialog_open` 置为 `false`，再通过 `window.defer` 延迟执行 `window.close_dialog`。关闭回调中的状态清理保持幂等；打开条件仍要求无活动弹窗，避免关闭动画期间重复打开。

## 卡片与加载

添加订阅按钮使用 Button 内置 loading Spinner。单张订阅卡片处于更新中时，标题旁显示小型 Spinner，同时“更新订阅”菜单项禁用。

卡片只保留三层核心信息：名称与启用圆点、到期时间与临近过期提示、用量 Progress。启用状态用 success 绿点或 muted 灰点表达。URL 派生订阅名称时会先做 percent-decode，因此 `%E7%99%BD...` 这类路径会显示为可读中文。

## 程序配置订阅设置

`application` YAML 新增：

- `subscription-auto-update`：是否定期更新；
- `subscription-update-interval`：更新间隔小时数，最小 1；
- `subscription-restart-core`：更新后是否重启内核。

本轮实现设置持久化和界面编辑。定期后台刷新与内核重启依赖进程生命周期能力，当前仅保存配置并在界面描述中注明边界。

## 验证

隔离运行中使用真实测试链接添加订阅，SQLite 与 `subscribes/` 文件同步生成；编辑保存后数据库名称更新；删除后数据库记录与本地 YAML 均清理，且应用保持存活。
