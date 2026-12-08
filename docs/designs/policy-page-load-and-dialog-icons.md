# 分流策略页加载与对话框图标：设计

## 边界
- `src/app.rs`：`PolicyPageData`、`read_policy_page`、`App::load_policy_page`、`App::apply_policy_page`。
- `src/pages/policy_groups/exits.rs`：「添加到策略组」对话框。

## 状态归属
不变：出口分组、策略组、路由规则、预设仍在 `App` 的各个状态里。

## 数据流
1. `enter_page(PolicyGroups)` → `load_policy_page`：在界面线程上只取节点条目和 geo 设置（几毫秒）。
2. 后台线程：读出口分组 → 同步成员（写库）→ 算每组节点 → 读策略组、路由规则、预设。
3. 结果通过通道回来，`apply_policy_page` 一次写入并重绘。

## 空状态与错误
- 读取失败：各自的 `error` 字段照旧写入。
- 同步成员失败：写进 `node_groups.error`。
- 内置「默认节点」组不在库里时，`ensure_default_group` 仍在界面线程上补写（只在缺的时候写一次）。

## 图标
对话框每行：勾选框 → 18 px 图标（没有图标时占位）→ 名称。与树和表格一致。

## 测试
- `read_policy_page`：临时库里存一个出口分组和一个策略组，读回来后分组、成员、策略组、规则、预设都对。
