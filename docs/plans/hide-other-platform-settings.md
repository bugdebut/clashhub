# 隐藏非本平台的设置项

## 目标
「Mihomo 配置」页只显示本平台内核会读的设置项：「仅其它平台」的项与「在本平台不生效」的项不再显示。

## 依据
- 用户决定：两类都隐藏；不补平台标注（保持现有的 Linux、macOS、Android 标注）。
- 现有标注见 `src/features/mihomo_config/fields.rs`；分组的既有设计见 `docs/designs/mihomo-config-page-platform-fields.md`。

## 范围
- `src/features/mihomo_config/fields.rs`：本平台判定、范围是否适用。
- `src/features/mihomo_config/mod.rs`：按平台过滤分组与字段的方法（只影响显示）。
- `src/pages/settings/global_settings.rs`：页面改用过滤后的分组。
- 不改：标注本身、默认值、`settings.yaml` 与运行时配置的写入。

## 步骤
1. 测试先行（先失败）：其它平台的项不显示；在本平台不生效的项不显示；隐藏的项照旧写入运行时配置。
2. 实现过滤。
3. 门禁：fmt、check、test、clippy。
4. 重新构建并在 Windows 上目视确认。

## 风险
- Windows 不在 `Platform` 里：本平台是「无」，所以所有「仅 X」的项在 Windows 上都隐藏。（这一条 ✓ 已经不成立 ✓：Windows ✓ 进了 `Platform` ✓，见 ADR 0044 ✓。）
- 隐藏只影响显示：值仍写进 `settings.yaml` 与 `runtime.yaml`（设置可能跨设备共用）。
- macOS 上的效果只能靠单元测试验证，本机（Windows）只能目视 Windows 的结果。