# 设计：图标集加上圆形国旗（circle-flags）

## 清单

`src/config/icons/circle-flags.json`：`{"icons":[{"name":"ad","url":"…/flags/ad.svg"}, …]}`，
按 ISO 3166-1 alpha-2 的 249 个代码生成，名字就是小写代码。这个文件跟着程序一起装，所以没有网络也能选。

## 分组

- `CIRCLE_FLAGS_PACK_PATH` = `https://raw.githubusercontent.com/HatScripts/circle-flags/gh-pages/flags/`
- `Icon::folder()` 见到这个前缀就归到 `CIRCLE_FLAGS_FOLDER`（`circle-flags`），和 Qure 一样按包分组。
- `group_name` 把这个分组显示成「圆形国旗」。

## 名字

`icon_name` 去掉 `.png` 和 `.svg`，两个包的文件名写法不同，名字统一成没有后缀的。

## SVG 怎么画

- `features::icons::drawn_svg(url, path, size, cx)`：读缓存下来的文件，交给 `cx.svg_renderer()`
  解析并按两倍大小渲染成 `Arc<RenderImage>`，按「地址 + 大小」记在一个全局缓存里（和 `features::flags` 一样）。
- `pages::components::icon_picker::picture`：地址以 `.svg` 结尾时走 `drawn_svg` 画；其余照旧用 `img(path)`。
  画不出来时仍显示占位，等下载完成后再画。
- 下载与缓存文件不变（`features::web_image`，按地址的哈希存字节，不看后缀）。

## 更新

「更新图标集」仍然只下载那三个有 JSON 清单的包；圆形国旗来自内置的那份，存下来的那份和内置的那份合起来用，
所以更新之后它还在。

## 测试

- 内置的圆形国旗：数量、地址都是 SVG、名字是两位小写代码、分组是「圆形国旗」。
- `icon_name` 去掉两种后缀。
