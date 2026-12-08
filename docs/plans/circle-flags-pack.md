# 计划：图标集加上圆形国旗（circle-flags）

## 目标

图标集里多一个「圆形国旗」包：HatScripts/circle-flags 的圆形国旗（SVG），在图标选择器里能搜、能选、能存。

## 验收标准

1. 图标选择器里多一个「圆形国旗」分组，里面是按 ISO 3166-1 两位代码生成的国旗（约 250 个）。
2. 每个国旗的地址是 `https://raw.githubusercontent.com/HatScripts/circle-flags/gh-pages/flags/{代码}.svg`。
3. 国旗是 SVG：选择器、编辑框里的图标字段、分组的图标都能画出来（用 SVG 渲染器，不是 `img`）。
4. 「更新图标集」之后圆形国旗还在（存下来的那份和内置的那份合起来用）。
5. 门禁全绿：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings`。

## 受影响的页面与模块

- `src/config/icons/circle-flags.json`（新）：内置的清单。
- `src/features/icons/mod.rs`：第 4 个包（`CIRCLE_FLAGS_PACK_PATH`、`CIRCLE_FLAGS_FOLDER`、`BUNDLED`、
  `group_name`、`icon_name` 去掉 `.svg`、`drawn_svg` 画 SVG 并缓存）。
- `src/pages/components/icon_picker.rs`：`picture` 对 `.svg` 地址走 SVG 渲染器。
- 不涉及导航与外壳区域，`ui-regions.json` 不改。

## 不做的事

- 不接入「更新图标集」：那个仓库里没有 JSON 清单，只有 `gallery.md` 和 SVG 文件。
- 不核对清单：这个机器连不上 GitHub，清单按 ISO 代码生成，仓库里多出来的地区旗（如 `gb-eng`）没有。

## 测试

- 内置的圆形国旗在一个分组里，地址都是 SVG，名字都是两位小写代码。
- `icon_name` 去掉 `.svg` 和 `.png`。
- 先跑测试确认失败，再实现。

## 风险

- 清单里的代码在仓库里可能不存在（没联网核对）：画不出来的图标会显示占位。
- SVG 渲染要读缓存文件并渲染，比 PNG 多一步；画好的图按「地址 + 大小」缓存，每帧不再重画。

## 回退

删掉 `src/config/icons/circle-flags.json`，去掉 `BUNDLED` 里的那一项和 `picture` 里 SVG 的分支即可。
