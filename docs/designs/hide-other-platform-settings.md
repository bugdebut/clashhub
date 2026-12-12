# 设计：隐藏非本平台的设置项

> 修订：Windows ✓ 进了 `Platform` ✓（docs/decisions/0044-external-controller-option.md ✓）：命名管道 ✓ 是 Windows 的选项 ✓，所以本平台在 Windows 上不再是「无」✓。

## 决策

- **本平台**：`Platform::current() -> Option<Platform>`。Linux、macOS、Android、Windows 各返回一个；其它系统返回 `None`（内核没有只在这些系统上读的选项）✓（Windows ✓ 是 ADR 0044 ✓ 加进去的 ✓）。
- **适用规则**：`Any` 恒显示；`Only(p)` 只在本平台是 `p` 时显示；`Except(p)` 在本平台是 `p` 时隐藏。
- **过滤位置**：模型层新增 `MihomoSettings::groups_for_platform(category, platform)`，页面调用它并传 `Platform::current()`。`groups_for` 保持不过滤，值读取、列表判断与既有测试都不受影响。
- **组与字段都过滤**：顶层标量（如 `routing-mark`、`external-controller-routing-mark`）不在平台分组里，只按组过滤会漏掉；过滤后没有字段的组不返回。
- **只影响显示**：`values`、`is_list`、`list_is_numeric`、保存与运行时配置都读全量的 `self.groups` / `self.values`，被隐藏的键照旧写进 `settings.yaml` 与 `runtime.yaml`。
- **不补标注**：按用户决定，Windows 专属项（如 `external-controller-pipe`）仍显示。

## 页面

- 树里的「仅 Linux」「仅 macOS」「仅 Android」「iptables · 仅 Linux」「clash-for-android · 仅 Android」在别的平台上消失。
- 隐藏的项不渲染，所以搜索也搜不到。
- 说明里「X 上不生效」的提示保留：剩下的都是别的平台。

## 测试

- 各平台：只显示本平台的项；在本平台不生效的项不显示；没有字段的组不返回。
- 隐藏的项仍能读写，并仍进入运行时配置。