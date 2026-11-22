# 计划：mihomo 配置页面的中文标题与平台特化项

## 目标

`page.mihomo` 现在把 `src/config/default.yaml` 的键名直接当标签用（`mixed-port`、`allow-lan`…），
用户看不出每个选项是什么、内核在哪台机器上才认它。页面要改成：

- 每个选项都有中文标题和一句说明，说明写清这个选项做什么、依赖什么。
- 只有某个平台才生效的选项单独分组，折叠在一起，不和通用选项混在一列。
- 数字选项只接受数字输入，不再用带加减号的步进控件。

## 验收标准

- 页面上每个字段的标签都是中文标题，不再是 YAML 键名；说明里带 YAML 键名，方便对着文件改。
- TUN 页面的「仅 Linux」「仅 Android」「仅 macOS」三组各自只放自己平台的选项，默认折叠。
- 全局页面的「仅 Linux」组放 `routing-mark`、`external-controller-routing-mark`。
- 数字字段用普通输入框，输入非数字字符时不会写进配置（值仍是数字）。
- `global-client-fingerprint` 从页面和默认配置里去掉（内核已经移除这个键，填了每次启动都报错）。
- 补上 macOS 专用的 `recvmsgx`、`sendmsgx`（内核 `tun.go` 里标了 darwin special config）。
- 平台特化项仍然写进 `runtime.yaml`：用户改过的设置不因为平台不同而丢掉。
- `cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy` 全部通过。

## 受影响的 ID

- 页面：`page.mihomo`（`src/pages/settings/global_settings.rs`）。
- 没有导航变化，没有新的 shell 区域。

## 模块

- `src/features/mihomo_config/fields.rs`（新）：选项的中文标题、说明、平台范围、单位的元数据表。
- `src/features/mihomo_config/mod.rs`：`ConfigField` / `ConfigGroup` 的模型与分组规则。
- `src/pages/settings/global_settings.rs`：标签与说明的渲染、数字输入。
- `src/config/default.yaml`：去掉已废弃的键，补上 macOS 专用的两个键。

## 测试

- 单元测试：默认配置里的每个字段都有中文标题；平台分组把字段分到了正确的组；数字过滤只留下数字。
- 回归测试：分组、覆盖 diff、深合并、空值清理、稀疏保存那几个既有测试继续通过。

## 风险

- 元数据表和 `default.yaml` 会各写一遍字段路径，两边对不上就会漏掉标题 → 用一个测试比对两边。
- 折叠分组会改变 SettingGroup 的顺序，页面上的滚动位置和搜索关键字会变 → 关键字同时收中文标题。
- 去掉 `global-client-fingerprint` 是删掉一个用户可能已经填过的键：它是内核已经移除的键，保留只会
  让内核每次启动报错；覆盖文件里已有的这个键在读取时要一并忽略。
