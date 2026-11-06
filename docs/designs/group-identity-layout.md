# 出口分组与策略分组的图标布局设计

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `pages/policy_groups/identity.rs` | 分组身份块：图标、名称、类型、当前节点；读内核报的当前节点 | `pages/components/icon_picker`、`app.policy_groups.selections` |
| `pages/components/icon_picker.rs` | 按尺寸绘制分组图标 | `features/icons` |
| `pages/components/node_card.rs` | 节点卡片与出口分组成员卡片；成员卡片带图标 | `pages/components/icon_picker` |
| `pages/policy_groups/groups.rs`、`exits.rs` | 组合身份块与卡片其余部分（展开、测速、右键菜单、拖动） | `pages/policy_groups/identity` |

身份块是纯展示，读状态的部分只有一处（当前节点），所以放在页面模块里而不是 `features`。

## 2. 状态归属

不新增状态。当前节点来自 `app.policy_groups.selections`：内核 `/proxies` 里每个代理组的 `now` 字段，键是组名。出口分组与策略组在运行时配置里都是同名代理组，所以两者用同一份数据。

## 3. 布局

```text
┌──────────────────────────────────────────┐
│ [icon]  出口分组名                [测速]    │
│         [手动选择] 白月光 - 🇦🇷 V阿根廷     │
│         [12 个节点] [已启用]               │
│         条件摘要                            │
└──────────────────────────────────────────┘
```

- 图标固定 40 px，没有图标时保留同样大小的空位，各卡片的名称对齐。
- 名称是 `text_lg` 粗体；展开箭头在名称前。
- 第二行是类型标签（primary 描边）、当前节点名（弱化文字）与其它标签（节点数、启用状态），可换行。
- 卡片其余部分（测速按钮、右键菜单、拖动、条件摘要、展开后的成员卡片）不变。

## 4. 当前节点

- 内核对 `Selector`、`URLTest`、`Fallback` 报 `now`，即当前生效的成员。
- `LoadBalance` 不报单一节点，身份块显示「按节点分配」。
- 内核没运行、或分组没有被写进运行时配置（被禁用、没有匹配节点、名称与节点重名）时，没有当前节点，显示「未选择节点」。

## 5. 错误与空状态

- 没有图标的分组：留空位，不显示占位图案。
- 没有当前节点：显示「未选择节点」，不显示旧的节点名。

## 6. 测试策略

- 界面：`cargo check` 与 clippy 覆盖编译；布局与标签颜色需要用户在运行的应用里确认。
- 本次没有新的纯函数，因此没有新的单元测试。

## 7. 回退

把两个页面的头部改回原来的 `div()` 组合，删除 `identity.rs`，`icon_picker.rs` 的 `group_icon_sized` 与 `GROUP_ICON_SIZE` 一起删除即可。
