# 节点分组（按条件筛选节点）

日期：2026-11-01

## 目标

1. 在侧边栏"节点"下面增加"节点分组"页面。
2. 分组由若干条件组成：条件可以看节点名称、协议、订阅，运算符支持包含/等于/属于其一等；条件之间用 AND（全部满足）或 OR（任一满足）组合。
3. 提供图形化界面配置条件，不需要手写 YAML。
4. 评估是否可以用 `garde_derive`（<https://crates.io/crates/garde_derive>）实现条件配置的校验。

## 验收标准

- 侧边栏"节点"下方出现"节点分组"，页面 ID 为 `page.node_groups`。
- 分组可新建、编辑、删除；条件行可增删；字段与运算符用下拉选择，值用输入框填写。
- 页面显示每个分组命中的节点数量与节点名称。
- 分组保存在应用数据目录的 `node-groups.yaml`，重启后仍在；文件损坏时报错而不是清空。
- 保存前校验：名称非空、条件至少一条、条件的值非空、字段与运算符的组合受支持；校验不通过时给出中文原因且不写文件。
- 名称/协议/订阅的比较不区分大小写。

## garde_derive 评估

| 事项 | 结论 |
|---|---|
| 最新版本 | `garde` / `garde_derive` 0.23.0（2026-05-23），Rust 1.87+，MIT OR Apache-2.0，维护活跃，下载量约 600 万 |
| 能力 | 对**固定结构**的类型做字段级校验（`length`、`dive`、`custom` 等），产出带路径的错误报告 |
| 与本需求的匹配度 | 分组结构（名称 + 条件列表 + 每条条件的字段/运算符/值）可以挂 `Validate`，但界面允许用户自由增删条件，条件条数与内容都是运行时数据；"值是否必填""字段与运算符是否匹配"这类规则天然是动态的，最终仍要写成 `custom` 规则 |
| 代价 | 新增一个过程宏依赖（`garde_derive`）及其传递依赖（`compact_str`、`smallvec`），换取约 40 行手写校验能覆盖的规则；错误报告还要再转一层才能变成界面的中文提示 |

**结论：不引入 `garde_derive`。** 校验集中在 `features/node_groups::validate` 一个函数里，将来若要换成 garde，只需替换该函数与结构体派生。

## 影响范围

- `src/features/node_groups/`：分组模型、条件求值、校验、YAML 存取。
- `src/pages/node_groups.rs`：分组页面与条件编辑对话框。
- `src/pages/mod.rs`：页面注册表新增 `page.node_groups`。
- `src/ui/sidebar.rs`：侧边栏新增入口。
- `src/app.rs`：分组状态与增删改动作。
- 文档：ADR 0019、`docs/ui-map.md`、`ui-regions.json`、`docs/architecture.md`、README。

## 风险

- 条件里的协议名来自内核报告的写法（如 `Vless`），用户习惯写小写；比较不区分大小写以避免误判。
- 分组只存在于应用侧，不写进 mihomo 运行时配置，因此不会影响内核的路由与选组。
- 节点列表来自内核；内核未运行时分组页面没有节点可匹配，只能看到条件本身。

## 实施步骤

1. `features/node_groups`：模型、条件求值、校验、存取。
2. `pages/node_groups.rs`：分组列表与条件编辑对话框。
3. 页面注册、侧边栏入口、应用状态与动作。
4. 测试与文档。

## 实施记录（2026-11-01）

- 新功能模块 `src/features/node_groups/`：`mod.rs`（模型、条件求值、校验、状态）、`store.rs`（`node-groups.yaml` 存取）。
- 条件字段：节点名称 / 协议 / 订阅；运算符：包含 / 不包含 / 等于 / 不等于 / 开头是 / 结尾是 / 属于其一。字段决定可用运算符，比较不区分大小写；条件为空的分组不匹配任何节点。
- 校验集中在 `features::node_groups::validate`，返回中文原因；**未引入 `garde_derive`**，评估见上与 ADR 0019。
- 新页面 `src/pages/node_groups.rs`（`page.node_groups`）：分组卡片（名称、命中数量、条件摘要、命中的节点名）与条件编辑对话框（名称输入、满足方式下拉、条件行：字段下拉 + 运算符下拉 + 值输入 + 删除、添加条件）。
- 侧边栏："节点"之下新增"节点分组"（`IconName::FolderTree`）。
- 应用状态 `App::node_groups`（`NodeGroupsState`），动作 `load_node_groups`、`save_node_group`、`delete_node_group`；进入页面时刷新节点列表并重新读取分组。
- 文档：ADR 0019、`docs/ui-map.md`、`ui-regions.json`、`docs/architecture.md`、README。
- 测试门禁：`cargo fmt --check` 通过；`cargo check --all-targets` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 173 个通过（新增 18 个）。
- 未验证：分组页面与条件编辑对话框的实际交互与外观，需要用户在运行的应用里确认。
