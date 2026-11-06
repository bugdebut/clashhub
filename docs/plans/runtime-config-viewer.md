# 计划：运行时配置查看器增强（高亮、折叠、内文搜索）

## 目标

把"查看运行时配置"弹窗从纯文本升级为只读编辑器视图，提供：

1. YAML 语法高亮。
2. 代码折叠。
3. 文内搜索。
4. 只读、行号、自动换行。

## 页面与区域

- `page.core`（内核管理）中的"查看运行时配置"弹窗。弹窗属于页面内容，不新增导航或页面 ID。

## 已确认的依赖事实（来自 gpui-component 0.8.1 / gpui-base 0.8.1 源码）

| 能力 | 来源 | 当前是否可用 | 依赖 |
|---|---|---|---|
| 只读 | `Editor::readonly(true)` | 可用 | 无 |
| 行号 | `EditorState::line_number(true)` | 可用 | 无 |
| 自动换行 | `EditorState::soft_wrap(true)` | 可用 | 无 |
| 内文搜索 | `EditorState::searchable(true)`（默认已开启） | 可用 | 无 |
| 语法高亮 | `InputHighlighterFactory`，按语言名注册 | **不可用**（YAML 未注册） | `tree-sitter` 与 `tree-sitter-yaml` |
| 代码折叠 | 高亮器的 `fold_ranges` | **不可用**（随高亮器一起） | 同上 |

关键结论：

- YAML 高亮只在 `tree-sitter-yaml` 特性下注册（`gpui-component/src/highlighter/languages.rs`）。`syntect` 路径不提供 YAML。
- `gpui-kit` 0.8.1 没有转发 `tree-sitter-yaml`，因此要启用它，项目需要直接依赖 `gpui-component`（与 `gpui-kit` 版本一致）并开启该特性。
- 折叠与高亮共用同一个高亮器，因此折叠不能脱离这个依赖单独实现。

## 需要的技术变更（需要用户确认）

启用 `tree-sitter-yaml` 会：

- 在 `Cargo.toml` 新增直接依赖 `gpui-component = { version = "0.8.1", features = ["tree-sitter-yaml"] }`（或等价的 features 配置），并更新 lockfile。
- 引入 `tree-sitter` 运行时与 `tree-sitter-yaml` 语法 crate，增加编译时间与二进制体积。
- 按 `docs/technology/README.md`，需要在 `docs/technology/stack.md` 登记，并在 `docs/decisions/` 新增 ADR。

替代方案：

1. **启用 tree-sitter-yaml（推荐）**：完整支持高亮与折叠，依赖最少（只启用 YAML，不启用整个 `tree-sitter-languages`）。
2. **只做搜索、行号、只读，不做高亮与折叠**：零新依赖，但不满足用户要求的高亮与折叠。
3. **自实现 YAML 着色与折叠**：工作量大，且与 gpui 编辑器的装饰层耦合，维护成本高，不推荐。

## 验收标准

1. 弹窗以只读编辑器显示 `runtime.yaml`，不可编辑。
2. 显示行号，长行可自动换行。
3. 可以用快捷键（编辑器默认搜索快捷键）在文内搜索并跳转匹配。
4. （依赖确认后）YAML 键、字符串、注释等有语法高亮。
5. （依赖确认后）顶层与嵌套的映射、列表可以折叠与展开。
6. 门禁通过：fmt、check、clippy（`-D warnings`）、test。

## 范围

- `src/pages/settings/core.rs`：把弹窗内容从 `div` 文本替换为只读 `Editor`。
- `src/pages/settings/state.rs`、`src/app.rs`：如需保存编辑器状态（`Entity<EditorState>`），在打开弹窗时创建。
- `Cargo.toml`、`Cargo.lock`、`docs/technology/stack.md`、`docs/decisions/0009-*.md`：仅当采用高亮方案时。

## 非目标

- 不允许编辑 `runtime.yaml`（用户已确认只读）。
- 不做其他语言的高亮（只启用 YAML）。
- 不做保存或导出功能。

## 风险

- **依赖与编译**：tree-sitter 会增加编译时间与体积，需要记录实际数值。
- **只读编辑器的焦点与快捷键**：需要确认只读状态下搜索仍可用。
- **弹窗内编辑器实体的生命周期**：每次打开应重新创建编辑器状态，关闭时释放，避免残留旧内容。

## 状态

- [x] 规划
- [x] 设计（依赖方案已由用户确认：启用 `tree-sitter-yaml`）
- [x] 编码（只读、行号、换行、搜索、YAML 高亮、折叠）
- [x] 测试（门禁通过；运行应用中高亮与折叠已由用户确认）
- [ ] 文档（技术栈登记与 ADR 待补）

## 后续需求与限制（2026-10-31）

用户要求：折叠箭头常显；折叠后用 `[...]` 占位，避免误以为只有一行代码。

经源码确认，两项都无法通过公开 API 实现：

- **展开箭头常显**：`gpui-base/src/input/base/element.rs` 的 `paint_fold_icons` 中，展开状态的图标仅在悬停或光标位于该行时绘制（`if !is_hovered && !is_current_line && !is_folded { continue; }`）。`fold_icon_renderer` 只能改变图标外观，不能改变绘制条件。
- **折叠占位 `[...]`**：`display_map`（FoldMap）只投影隐藏行，首行原样显示，gpui-base 中没有占位符渲染，也没有配置项。

实现上述两点需要修改 gpui-base 源码（经 `[patch.crates-io]` vendored），与之前撤回的 AutoFill 补丁性质相同，维护成本需要用户确认。

### 决定（2026-10-31）

用户选择 B：不改 gpui-base，在查看器中加入说明文字（已实现）。

### 再次确认：折叠显示 `tun: [...]`

用户进一步说明期望：折叠 `tun` 代码块时显示为 `tun: [...]`。经源码确认，这同样无法通过公开接口实现：

- 折叠行的尾部内容由布局层的 `InputLine`/`InlineFragment`（`pub(crate)`）决定，外部无法追加内容。
- 行内 token 机制（`install_token_presentation`）标注为 `#[doc(hidden)]`、"Not part of the supported API"，且替换的是文本中的既有片段，不是在行尾追加占位。

因此实现该效果需要修改 gpui-base 的行布局代码（vendored 补丁）。这一点与此前的 A 方案相同，待用户再次决定。


## 折叠规则修正（2026-10-31）

用户反馈两点：

1. 折叠非顶级的 `ntp` 会整体折叠整个文件；末级节点不应显示折叠按钮。
2. 面板应填满工作区高度。

### 根因（源码确认）

- YAML 没有语法级的折叠查询（`gpui-component/src/highlighter/languages/` 中无 `yaml`），折叠区间由通用的 `input_adapter.rs::extract_fold_ranges_in_range` 生成。
- 该函数为**每个**跨越两行以上的命名节点生成区间，包括 `document`、`stream`、`block_mapping` 等包装节点。
- `dedup_by_key(start_line)` 让第 0 行的根区间覆盖 `ntp` 自己的区间，于是折叠 `ntp` 等价于折叠整个文件。
- 标量叶子节点跨行时（如多行字符串）也会生成区间，因此末级节点出现折叠按钮。

### 修复范围

- 仅对 YAML 生效：`fold_ranges` 按语言分派，其它 tree-sitter 语言保持原行为。
- 只为 `block_mapping_pair` 与 `block_sequence_item` 生成区间，且节点必须包含子映射或子序列（即存在可折叠的子结构）。
- 不再让包装节点参与区间生成。

这是对 gpui-component 0.8.1 的又一处 vendored 修改，见 `docs/decisions/0010-vendored-gpui-base-fold-placeholder.md` 的范围扩展。

### 面板高度（2026-10-31 结论）

- GPUI Kit 的 `Sheet` 是窗口级覆盖层：高度 = 窗口视口 − 主题 `sheet.margin_top`，底部固定为 0。它无法限定在工作区（顶栏 48px 与状态栏 28px 之间），因此会覆盖状态栏，顶部也与顶栏错位。
- `Sheet` 没有对外的定位或底部偏移接口，不能通过 builder 修正。
- 决定放弃 `Sheet`，改为在工作区内渲染绝对定位的面板层：顶部与底部由工作区决定，宽度可拖动（左边缘手柄，使用 `on_drag` / `on_drag_move`）。
- 不修改依赖：只使用 GPUI 与 GPUI Kit 的已有能力。
- 同时撤回此前为 `Sheet` 增加的 `scroll_body` 选项（已在 vendored 补丁撤回时一并删除）。

### 编辑器控件问题（2026-10-31 结论）

- YAML 高亮、行号、搜索由 GPUI Kit 原生 `Editor` 提供，已确认正常。
- 顶级 `ntp:` 折叠会隐藏整个文件：这是 GPUI Kit 通用 YAML 折叠区间生成的行为（tree-sitter 节点范围与 `dedup` 的结果），并非本项目代码产生。按用户要求，控件本身的问题暂不处理。

## 订阅 "proxies 不是列表" 问题（2026-10-31）

### 现象

运行时合并时提示 "白月光 的 proxies 不是列表，已跳过"。

### 根因（已验证）

- 不是 base64 解码问题：下载链接的原始响应就是 9 字节的明文 `proxies:\n`（curl 直接确认，HTTP 200，响应头带有 `subscription-userinfo`）。
- 服务端当时返回的订阅没有任何节点。`proxies:` 在 YAML 中是 `null`。
- 合并逻辑把 `null` 当作"格式错误"，并且订阅保存时没有拒绝空订阅。

### 修复

- 合并层：`proxies: null` 视为没有节点，不再产生警告；其它非列表值仍报警告。
- 订阅层：`validate_profile_text` 要求订阅至少提供一种节点来源（非空 `proxies` 或 `proxy-providers`），否则保存失败并给出错误。
- 测试：合并层与订阅层各新增一个用例，修复前合并层用例失败，修复后通过。

### 未处理（需用户决定）

- 已保存的订阅 "白月光" 对应的文件仍是空的 `proxies:`。新规则只拦截新下载，不会自动删除用户的订阅记录。建议在订阅页重新更新该订阅；若上游仍为空，应删除该订阅。

## 通用订阅（分享链接列表）支持（2026-10-31）

### 需求（用户确认）

- 支持协议：ss、trojan、vmess、vless。
- 遇到不支持或无法解析的行：跳过并继续，在订阅页提示被跳过的行数。

### 设计

- 新模块 `subscription_manager/share_links.rs`：纯函数，把分享链接列表转换为 mihomo `proxies` 列表。
- 数据流：下载 → 若不是 YAML 映射，则尝试按分享链接解析（先 base64 解码，再逐行解析）→ 生成 `proxies:` YAML → 通过原有的 `validate_profile_text` 校验后保存。
- 字段映射依据 mihomo 官方文档（raw markdown，已核对）：
  - ss：`cipher`、`password`，`plugin`/`plugin-opts` 暂不支持（遇到则跳过该行）。
  - trojan：`password`、`sni`、`network`、`skip-cert-verify`。
  - vmess：`uuid`、`alterId`、`cipher`、`tls`、`servername`、`network`。
  - vless：`uuid`、`flow`、`tls`、`servername`、`network`、`packet-encoding`。
- 节点名称取链接的 `#fragment`（URL 解码），缺省时用 `协议-host:port`。
- 与 YAML 订阅互不影响：YAML 映射订阅走原路径。

### 实施结果（2026-10-31）

- 新增 `subscription_manager/share_links.rs`，支持 ss、trojan、vmess、vless。字段映射依据 mihomo 官方文档（raw markdown）。
- 下载流程：先按 YAML 解析；失败且内容像分享链接时，才走转换。YAML 订阅路径不变（有测试守护：YAML 永远不会被路由到转换）。
- 不支持或无法解析的行被跳过并计数（`SubscriptionPayload.skipped`）。
- 明确不支持并跳过：VLESS 的 Reality、VLESS encryption、ss 插件、除 tcp/ws/grpc 之外的传输层。
- 名称中的 `#fragment` 做 URL 解码（修复了 `Node%20A` 未解码的问题）。
- 测试：converter 9 个用例 + 1 个路由守护用例，全部通过。
- 门禁：fmt、check、clippy（-D warnings）、test（83 passed）均退出码 0。

#### 尚未覆盖

- 跳过行数已接到订阅页：添加成功但有跳过行时，显示可关闭的警告条（`add_notice`，与错误条分开）。UI 路径未做自动化测试，需运行应用目视确认。
- 网络下载分支没有自动化测试（需要外网订阅源），只有解析与路由层测试。

## 节点菜单（2026-10-31）

### 需求（用户确认）

- 在订阅菜单下方新增"节点"菜单，列出所有启用订阅中的节点。
- 节点显示名为 `订阅名称 + 节点名称`。
- 测速：用户决定**暂不实现**，本阶段只展示节点。

### 测速调研结论（留待后续阶段）

- 选用 `mihomo-speedtest` CLI（ADR 0011），不作为库依赖。
- 必须使用 `--use-mihomo --mihomo-binary <内核路径>`；默认直连模式测到的是本机网络，已用同一 VLESS 节点实测对比（直连 70 ms，经代理 485 ms）。
- CLI 会把失败节点从 JSON 中省略（返回 `[]`），失败需以"结果缺失"判断，不能只看 JSON。
- 完整测速会下载数据（默认 50 MB），需要用户先决定测速深度。

### 实施结果（节点菜单，2026-10-31）

- 新增 `subscription_manager/nodes.rs`：纯函数，读取启用订阅的 YAML `proxies`，显示名为 `订阅名 + 节点名`；不可读的订阅会被报告，而不是隐藏；无名节点被跳过，其余保留。
- 新增页面 `page.nodes`（`src/pages/nodes.rs`），侧边栏位于"订阅"下方；进入页面时从存储重新读取。
- 测试：节点提取 6 个用例，全部通过；全量 89 个测试通过。
- 门禁：fmt、clippy（-D warnings）、test 均退出码 0。
- 文档：`docs/ui-map.md`、`ui-regions.json` 已登记 `page.nodes`。

#### 事故记录

- 实施过程中，探针程序曾误写入项目的 `src/main.rs`，覆盖了应用入口。已依据 crate 的初始化结构重建 `main.rs`（模块声明、`AppAssets`、`main` 的初始化与开窗）。
- 重建后全量测试与 clippy 通过，但没有 git 历史可逐字比对。**建议用户确认应用启动与原先一致**。

### 订阅排序与节点卡片（2026-10-31）

- 订阅页按**添加时间**倒序：新增 `created_at` 列，数据库升级到 `user_version = 2`。旧库的 `created_at` 以 `updated_at` 回填，这是唯一可用的近似值，旧订阅的先后顺序因此只是近似，直到重新添加。
- 排序以 `created_at` 为准，而非 `updated_at`：更新一个旧订阅不会把它顶到最前（有测试守护）。
- 节点页改为卡片布局，与订阅页相同的 3/2/1 响应式列数。
- 节点按来源订阅分组（tab 组件，首个为"全部"），按节点名排序，可切换升序/降序。
- 排序采用 Unicode 码点顺序：`香港 10` 排在 `香港 2` 前。这是有测试标注的明确选择，并非自然排序；如需按数字大小排序，需另行实现。
- 节点卡片标题使用 `订阅名 节点名`。（2026-11-01 已改为直接使用内核中的节点名称，见 nodes-from-core 计划。）
- 测试：store 3 个（含 v1 旧库升级、按添加时间排序），节点 11 个；全量 96 个通过。
