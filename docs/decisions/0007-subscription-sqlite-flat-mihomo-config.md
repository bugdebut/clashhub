# 0007：订阅设置使用 SQLite，订阅文件落盘，Mihomo 覆盖配置提升为顶层结构

## 背景

订阅管理需要保存可编辑元数据、启停状态、唯一文件名关联、用量和过期信息，同时订阅正文可能频繁更新。继续使用 YAML/JSON 保存全部状态会增加并发写入、唯一文件名关联和数据一致性处理。Mihomo 覆盖配置原本包在 `mihomo.root` 下，与最终 mihomo 配置文件结构不一致，后续合并到运行配置时需要额外拆包。

## 决策

1. 订阅设置保存到应用数据目录的 `subscriptions.sqlite3`，订阅正文保存为 `subscribes/{id}.yaml` 明文 YAML。SQLite 记录通过唯一 `file_name` 关联本地文件；删除订阅时同时清理数据库记录和文件。
2. 引入 `rusqlite` 的 `bundled` feature 作为嵌入式 SQLite 实现，避免依赖系统 SQLite 安装和版本差异。
3. 引入 `base64` crate 解码 Base64 订阅内容；先用 serde_yaml 验证明文配置，失败后再尝试 Base64 解码并重新验证，最终只保存明文 YAML。
4. Mihomo 默认与覆盖配置提升为顶层字段。`settings.yaml` 直接保存与默认 YAML 顶层结构一致的稀疏覆盖项；旧 `mihomo.root` 文件继续可读，并在下一次保存时迁移为新格式。

## 备选与后果

- 继续用 YAML/JSON 保存订阅设置：实现简单，但无法提供 SQLite 的事务、唯一约束和后续查询能力，需要自行维护文件名关联一致性，因此不采用。
- 使用系统 SQLite：可减少 bundled 编译时间，但要求各运行环境安装兼容版本；为了跨平台一致性选择 bundled。
- 手写 Base64 解码：可减少一个小依赖，但容易遗漏 padding/字符集边界，使用成熟 crate 更安全。

订阅正文仍为用户可管理的明文 mihomo 配置，可能包含节点和订阅信息，不写日志、不提交仓库。SQLite 与本地文件写入失败时保留可见错误，不静默清理数据。

## 回退

可移除订阅功能并回退订阅页为空态；SQLite 数据库和 `subscribes/` 文件保留，不自动删除。Mihomo 配置回退时可恢复旧读取函数，但不得删除或改写用户已有 `settings.yaml`。

## 关联

- `docs/plans/subscription-manager-flat-config.md`
- `docs/designs/subscription-manager-flat-config.md`
- `docs/technology/stack.md`
