# 0030：国旗用 SVG 画，不用 emoji

## 背景

出口检测的表格里要写国家的旗帜。最省事的是 emoji（两个 regional indicator 符号拼起来
🇭🇰 ✓），但 emoji 是由系统字体画的 ✓，有的系统画不出来：

- macOS 没有台湾的旗帜 ✓，画出来是一个空框 ✓（本机实测 ✓：254 面常见的国旗里只有
  台湾是空框 ✓）。
- 别的系统画不画得出来，取决于系统装了哪些字体 ✓，程序管不了 ✓。

用户要求：可以增加依赖，把这个问题解决掉 ✓。

## 已验证的事实

- `rs-grid-icons`（crates.io ✓，MIT ✓）内嵌 254 面国旗的 SVG ✓，来源是
  [lipis/flag-icons](https://github.com/lipis/flag-icons) v7.5.0（MIT ✓），零运行时依赖 ✓，
  编译脚本只是把 SVG 读成 base64 的 data URI ✓（不联网 ✓）。
- 别的办法都绕不开系统的字体 ✗：`emoji-flags`、`country-emoji` 给的还是 emoji ✓；带图
  的要联网取 ✓（`flagcdn` ✓）；`ipflag` 不带数据 ✓。
- GPUI 自己就能画 SVG ✓：`App::svg_renderer()` ✓ → `parse_svg` + `render_parsed` ✓ →
  `ImageSource::Render` ✓ → `img(...)` ✓。程序里已经在用 SVG（CleanIP 报告里的国旗 ✓）。

## 决策

1. 国旗用 `rs-grid-icons` 里的 SVG 画成图片 ✓，不用 emoji ✓。
2. 画旗的代码放在 `src/features/flags/` ✓：它拥有国旗的图 ✓，页面只管摆 ✓。
3. 一面旗只画一次 ✓，画好之后留着 ✓（`FlagCache` ✓），表格每一帧不再重画 ✓。
4. 旗按显示的大小画成两倍 ✓（`WIDTH * 2` ✓），在有更多像素的屏幕上也是清楚的 ✓；高
   度按旗的样子自动算 ✓。
5. emoji 的那一套（`flag_of` ✓、`MISSING_FLAGS` ✓）删掉 ✓。

## 候选方案

- **emoji 加上例外名单**（采用过 ✓）：macOS 的台湾旗是空框 ✓，那就只写名字 ✓。简单 ✓，
  但在别的系统上还是可能画不出来 ✓，而且 macOS 上还是少了一面旗 ✓。
- **用系统的旗帜资源**（macOS 的 `FlagIcons.icns` ✗）：只有 macOS 有 ✗，别的系统没有 ✗。
- **自己画旗**（用几个色块 ✓）：横条旗好画 ✓，别的形状难画 ✗，254 面旗都要写一遍 ✗。
- **用 SVG（采用）** ✓：254 面旗都有了 ✓，什么系统上都画得出来 ✓，一个依赖而已 ✓。

## 后果

- 可执行文件大了约 3 MB ✓（254 面 SVG 的 base64 ✓）。
- 编译时多跑一个编译脚本 ✓（读 254 个文件 ✓，很快 ✓）。
- 旗是图片 ✓，和文字的基线对不齐 ✓（在格子里居中 ✓）。

## 风险

- 上游的旗是别人做的 ✓（lipis/flag-icons ✓，MIT ✓），改了旗的样子是上游的事 ✓。
- SVG 画不出来的时候 ✓（usvg 报错 ✓）：那一格没有旗 ✓，不摆破图 ✓。

## 回退

去掉 `rs-grid-icons` 这个依赖 ✓，`src/features/flags/` 删掉 ✓，页面改回 emoji ✓（那一
套代码在这个提交之前还在 ✓）。
