# 规划：订阅弹窗稳定性、加载反馈与订阅设置

## 目标

1. 修复“编辑订阅”和“删除订阅”操作时应用闪退的问题。
2. 简化并美化订阅卡片：只突出名称、到期时间和用量信息；启用状态用绿点/灰点表示。
3. 添加订阅、手动更新订阅时显示 Spinner 加载反馈。
4. 程序配置页新增订阅设置：是否定期更新、定期更新间隔（小时）、更新后是否重启内核。

## 验收标准

1. 右键“编辑订阅”可打开、编辑、保存、取消，连续操作不闪退。
2. 右键“删除订阅”可确认、取消，删除后列表和本地文件同步刷新，连续操作不闪退。
3. 添加订阅时按钮进入 loading；手动更新单张卡片时卡片显示更新中的 Spinner，且更新菜单项禁用。
4. 卡片默认只显示名称、到期时间、用量 Progress；启用绿点，停用灰点；临近过期仍显示醒目提示。
5. `application` 默认 YAML 新增并持久化：
   - `subscription-auto-update: false`
   - `subscription-update-interval: 24`
   - `subscription-restart-core: false`
6. 程序配置页能编辑以上三个订阅设置；间隔限制为不小于 1 小时。
7. 使用用户提供的测试链接可添加订阅；该链接当前无 `Content-Disposition` / `Subscription-Userinfo` 响应头，名称应从 URL 派生，用量显示“未提供用量信息”。
8. 质量门禁通过：fmt、check、test、clippy、build。

## 设计

### 弹窗闪退修复

- 保持 `window.open_dialog` 的打开方式，但在保存、取消、删除按钮里不再同步执行“App 状态更新 + `window.close_dialog`”的嵌套路径。
- App 状态更新仍立即执行，让 `edit_dialog_open` / `delete_dialog_open` 先变为 `false`。
- 调用 `window.defer(cx, |window, cx| window.close_dialog(cx))`，把关闭动作推迟到当前 effect cycle 结束后执行，避免 `on_close`、菜单关闭回调和 App 刷新在同一调用栈内重入。
- `on_close` 中的状态清理保持幂等；打开逻辑仍要求 `dialog_open == true && !window.has_active_dialog(cx)`，避免关闭动画期间重复打开。
- 保存成功后仍由 App 方法清理编辑目标；删除确认后由 App 方法清理删除目标并刷新列表。

### 卡片与加载视觉

- 添加订阅按钮使用 `Button::loading(true)` 显示内置 Spinner，文案保持“添加订阅”，按钮在加载中禁用。
- 更新中的卡片在标题旁显示 GPUI Kit `Spinner`；右键“更新订阅”在该卡片 busy 时禁用。
- 卡片内容重排：
  - 第一行：启用状态圆点 + 订阅名称 + busy Spinner；
  - 第二行：到期时间，未提供 expire 时显示“无到期信息”；
  - 第三行：用量 Progress 与 `used / total（percent）`；
  - 更新失败不再堆在卡片正文中，页面级 action Alert 和菜单操作即可承载错误；如需要仅保留极小的错误提示。
- 启用状态点：启用 `theme().success`，停用 `theme().muted`，配 `title`/无障碍标签。

### 程序配置订阅设置

- `src/config/default.yaml` 的 `application` 段新增：
  - `subscription-auto-update`
  - `subscription-update-interval`
  - `subscription-restart-core`
- `ApplicationSettings` 新增 bool / number getter 与 setter；间隔保存为数字，页面输入最小值为 1。
- 程序配置页增加“订阅”设置组：
  - 定期更新：Switch；
  - 更新间隔：InputGroup 数值控件，单位“小时”；
  - 更新后重启内核：Switch，描述明确“当前仅保存配置；内核进程生命周期尚未接入”。
- 本次实现设置持久化与界面编辑；周期性后台刷新和真实内核重启后续接入进程管理时生效，不宣称已完成。

## 实施步骤

1. 重构订阅编辑/删除按钮回调，使用 `window.defer` 延迟关闭弹窗，并保持状态清理幂等。
2. 更新添加按钮和卡片 busy 视觉，接入 Spinner。
3. 简化并重排订阅卡片，改用绿点/灰点表示启用状态。
4. 扩展默认 YAML、ApplicationSettings 和程序配置页，新增三个订阅设置。
5. 增加 ApplicationSettings 测试，覆盖默认值、稀疏覆盖与非法间隔回退。
6. 运行完整质量门禁。
7. 使用隔离 HOME 和用户提供的订阅链接做添加验证；再验证编辑、删除、更新不闪退。

## 测试与验证

- 单元测试：新增订阅设置默认值、保存/重载、间隔最小值。
- UI 编译验证：Button loading、Spinner、InputGroup 数值控件。
- 实际运行：用户提供的 URL 应能添加成功，卡片名称来自 URL 路径，用量显示未提供。
- 回归：编辑/删除弹窗连续打开关闭不闪退；更新订阅 busy 状态正确。

## 风险与回退

- `window.defer` 只延迟关闭，不改变业务状态；若 GPUI Kit 行为变化，需要重新验证 Dialog 生命周期。
- 测试订阅链接当前没有用量/文件名响应头，因此不会显示默认文件名和 Subinfo；这属于兼容路径而非解析失败。
- 定期更新和更新后重启内核本次仅保存设置，不新增后台调度或内核进程管理。
