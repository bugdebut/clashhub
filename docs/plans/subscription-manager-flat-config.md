# 规划：内核更新提示、扁平 Mihomo 配置与订阅管理

## 目标

1. `page.core` 自动识别已安装 mihomo 版本；当线上最新 Release 更新时显示“更新内核”提示。
2. Mihomo 配置从 `mihomo.root` 提升为顶层结构，使 `settings.yaml` 与 mihomo 配置文件结构一致，便于后续合并。
3. `page.subscriptions` 变成订阅管理界面：通过 Input 快速下载远程订阅。
4. 订阅响应解析参考 mihomo-party：
   - `content-disposition` 中的 `Filename` / `filename*` 作为默认订阅名称；
   - `subscription-userinfo` 中的 `upload/download/total/expire` 作为用量和过期时间。
5. 订阅使用卡片展示，包含名称、用量进度条、过期时间、临近过期 Badge；右键菜单支持编辑名称/链接/User-Agent/启用状态、手动更新和删除。
6. 订阅内容支持明文 YAML 和 Base64 YAML；非法格式给出可见错误。明文配置保存到应用数据目录 `subscribes/`，订阅设置和唯一文件名关联保存到 SQLite。

## 验收标准

1. 启动后自动查询 GitHub 最新 mihomo Release；已安装版本低于最新稳定版时，“版本选择”旁显示更新提示。
2. 安装/更新内核后重新识别当前版本并清除或刷新更新提示。
3. `src/config/default.yaml` 中 Mihomo 字段全部位于顶层；`settings.yaml` 直接保存顶层稀疏覆盖项。
4. 旧格式 `mihomo.root` 覆盖文件仍可读取，并在下一次保存时迁移为新顶层格式，不丢失配置。
5. 订阅页可以输入 URL 添加订阅；默认名称来自响应头，未提供时使用 URL 派生名称或“远程订阅”。
6. 卡片显示 `upload + download / total` 的 Progress、过期时间和不足 7 天的过期提示。
7. 右键菜单可以编辑订阅名称、URL、User-Agent、启用状态，可以手动更新，也可以删除订阅；操作错误可见。
8. 明文 YAML 和 Base64 YAML 都能保存为明文 YAML；非 YAML、非 Base64 或解析失败时显示格式错误。
9. SQLite 中保存订阅设置，并唯一关联 `subscribes/{id}.yaml` 文件；删除订阅时清理数据库记录和本地文件。
10. 新增测试、完整质量门禁和隔离 HOME 最小运行验证通过。

## 受影响 ID 与模块

- `page.core`：`src/pages/settings/core.rs`、`src/pages/settings/state.rs`、`src/app.rs`、`src/features/core_manager/`。
- `page.mihomo`：`src/config/default.yaml`、`src/features/mihomo_config/`、既有配置测试与文档。
- `page.subscriptions`：从空态改为订阅管理页；新增 `src/features/subscription_manager/` 与 `src/pages/subscriptions/`。
- 技术栈：`Cargo.toml`、`Cargo.lock`、`docs/technology/stack.md`、技术变更清单和 ADR。
- 架构、README、UI map 同步更新；页面 ID 不变。

## 设计

### 内核更新提示

- 将 `download.rs` 的 `fetch_latest_release` 公开为可复用查询。
- 新增稳定版本比较函数，解析 `v1.19.33` 这类 tag 与 `installed_version()` 输出，按数字段比较；无法解析时不显示更新提示。
- `SettingsState` 增加 `update_available: Option<String>`。
- `App::default/start_initialization` 后仅在已安装内核时后台查询最新 Release；安装成功后重新比较。
- 内核管理页的“版本选择”旁显示“更新内核”文本 Badge/红点；点击仍进入现有 Release 弹窗。

### 扁平 Mihomo 配置

- `default.yaml` 改为：
  - `application` 保持程序配置段；
  - `allow-lan`、`dns`、`tun`、`ntp` 等 Mihomo 字段全部与 mihomo 配置一样位于顶层。
- `MihomoSettings` 的默认树是默认 YAML 去除 `application` 后的映射。
- `settings.yaml` 直接保存顶层稀疏覆盖项，不再包 `mihomo.root`。
- 读取覆盖文件时兼容两种格式：
  - 旧格式含 `mihomo.root`：提取其内容；
  - 新格式：去除可能的 `application` 键后作为顶层覆盖。
- 下一次保存统一写新格式。运行时 YAML 已经是顶层结构，无需改变。

### 订阅数据与解析

新增 `features/subscription_manager/`：

- `model.rs`：`Subscription`、`SubscriptionUsage`、`SubscriptionEdit`。
- `parser.rs`：
  - `parse_filename_header` 支持 `filename*=UTF-8''...` 和 `filename=...`；
  - `parse_subinfo_header` 解析 `upload/download/total/expire`；
  - `decode_profile_text` 先尝试明文 YAML，失败后尝试 Base64 解码再解析 YAML；
  - 时间戳格式化为本地日期，使用轻量日期转换实现，不新增 chrono 依赖。
- `store.rs`：SQLite 仓库，数据库文件为应用数据目录 `subscriptions.sqlite3`。
  - 表 `subscriptions`：id、name、url、user_agent、enabled、file_name、upload、download、total、expire、updated_at、last_error。
  - 文件名统一为 `subscribes/{id}.yaml`；id 使用时间和原子计数生成，SQLite 唯一约束兜底。
  - 提供 list/add/update_settings/mark_updated/remove；删除时清理数据库与文件。
- `download.rs`：使用现有 reqwest blocking 下载订阅文本和响应头；默认 User-Agent 可配置，保存失败/格式错误回传可见错误。

### 订阅 UI

- 页面顶部保留标题，提供 GPUI Kit Input 和“添加订阅”按钮。
- 卡片使用响应式 grid；信息包含名称、启用状态、更新时间、用量 Progress、过期时间与临近过期 Badge。
- 右键菜单：
  - 更新订阅；
  - 编辑订阅（打开 Dialog，包含名称、链接、User-Agent、启用 Switch）；
  - 启用/停用；
  - 删除订阅。
- 卡片上的更新错误和页面级添加错误用 Alert 或卡片内错误文本显示。
- 添加成功后清空输入框并刷新列表；不自动启动或切换 mihomo 配置。

### 新增依赖与技术栈流程

- `rusqlite = { version = "0.32", features = ["bundled"] }`：提供跨平台 SQLite，不依赖系统 SQLite；增加编译时间但减少平台差异。
- `base64 = "0.22"`：用于订阅内容 Base64 解码；不手写解码逻辑。
- 替代方案：继续用 YAML/JSON 保存订阅设置。无法满足 SQLite、唯一文件名关联和后续并发更新需求，不采用。
- 实施前更新 `docs/technology/stack.md`、技术变更清单，并新增 ADR 记录“SQLite + 本地明文订阅文件”的取舍。

## 实施步骤

1. 更新技术栈文档和 ADR，添加 rusqlite/base64 依赖。
2. 实现内核最新版本查询、版本比较、更新状态和 Badge。
3. 重构 `default.yaml` 与 `MihomoSettings` 顶层格式，兼容并迁移旧配置。
4. 实现订阅 parser/store/download 的纯逻辑与单元测试。
5. 在 App 中接入订阅仓库后台任务：加载、添加、更新、编辑、启停、删除。
6. 将 `page.subscriptions` 改为卡片式管理页，接入 Input、Progress、Badge、ContextMenu、Dialog。
7. 更新 README、架构、UI map、配置文档和旧 ADR 引用。
8. 执行完整质量门禁、隔离 HOME 最小运行验证和用户验证清单。

## 测试与验证

- 内核版本比较、最新版本状态更新。
- 新/旧 Mihomo 配置读取、顶层保存、旧格式迁移、runtime YAML 回归。
- Filename / Subinfo / 明文 YAML / Base64 YAML / 非法格式测试。
- SQLite 增删改查、唯一文件名、删除文件清理测试。
- UI 编译验证 Input、Progress、Badge、ContextMenu、Dialog 的真实 API。
- 隔离 HOME 启动应用，检查订阅页空态、添加错误提示和数据库初始化，不触发真实内核下载。

## 风险与回退

- `rusqlite/bundled` 会增加首次编译时间；如构建环境无法接受，可评估系统 SQLite feature，但必须重新验证跨平台。
- 旧 `settings.yaml` 迁移只改变包装结构，不改变字段路径语义；若迁移失败保留旧文件并显示错误。
- 远程订阅 URL 可能返回非 UTF-8 或超大内容；设置请求超时和文本大小上限，错误可见。
- 本任务不启动 Mihomo 进程、不切换当前订阅，只完成订阅文件与元数据管理。
