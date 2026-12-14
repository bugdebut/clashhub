# 导出不带节点：规划

## 目标

导出的分流策略文件只带会影响分流的东西（规则、规则集、策略组、出口分组的条件、geo 设置），
不带任何属于这台机器的节点信息。

## 验收标准

- 导出的文件里不出现节点名、也不出现节点 id（`订阅id/节点名`）✓。
- 出口分组保留名字、组合方式、条件、类型与参数，只把手工挑的 `nodes` 清空 ✓。
- 策略组保留名字、类型、参数与出口分组成员，去掉 `source: node` 的成员 ✓。
- `default_selected` 指向节点时去掉，指向出口分组时保留 ✓。
- 「导出内容」选「当前配置」和选「保存着的方案」都要过这一步 ✓。
- 「保存当前配置」存进 `policies/` 的那份**仍然带节点**：那是本机备份，不是分享 ✓。
- 导入照旧接受带节点成员的文件（老版本导出的、别人手写的）✓。

## 影响的 ID 与模块

| 项 | 值 |
|---|---|
| shell 区域 | 无 |
| 页面 | `page.policy_groups`（只改导出对话框的一句提示） |
| 模块 | `src/features/policy_presets/mod.rs`（`PolicyConfig::sharable`）、`src/app.rs`（两条导出路径） |
| 文档 | `docs/designs/policy-presets-import-export.md`、`README.md`、`.github/ISSUE_TEMPLATE/policy_share.yml` |
| 测试 | `src/features/policy_presets/mod.rs` 的单测 |

## 风险

- **导出不再是本机备份**：手工挑的节点不写进文件，换台机器或重装之后要靠「保存当前配置」的那份。
  这一点写进设计文档与对话框提示，不靠用户自己发现。
- 策略组去掉全部成员后成为空组：条件匹配不到任何东西时它本来就是空的，内核校验会挡下来。
- 旧预设文件里带节点：导出时读出来过一遍 `sharable()`，不会原样抄出去。

## 测试

- 分享出去的文件里没有节点名、没有节点 id，出口分组只剩条件。
- 策略组只剩分组成员。
- 手工挑的节点与指向节点的 `default_selected` 被去掉；指向出口分组时保留。
- 本机预设（`to_yaml`）仍然带节点名。

## 文档

- `docs/designs/policy-presets-import-export.md`：新增「导出不带节点」一节，改「导出」那段与页面头部说明。
- `README.md`：分享策略那段不再让用户自己删节点。
- `.github/ISSUE_TEMPLATE/policy_share.yml`：说明导出不含节点，但分组条件里可能带机场字样。
- `CHANGELOG.md`：`Unreleased` 一条。
