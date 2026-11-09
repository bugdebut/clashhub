# 修复：图标看不见（不自动更新的图标、侧边栏图标）

## 规划

**目标**：订阅卡片上「不自动更新」的划掉刷新图标要能看见；顺带把侧边栏里同样
看不见的图标一起修好。

**验收标准**

1. 订阅名称后面的划掉刷新图标在所有内置配色下都画得出来，不再是空白。
2. 侧边栏的 首页 / 订阅 / 分流策略 / 调试 四项也有图标。
3. 图标颜色用主题的次要文字色 `secondary_foreground`（次要*背景*色
   `secondary` 是卡片自己的底色，用它等于把图标画在底色上，仍然看不见）。
4. 加一条测试，程序里用到的每个图标都能从登记的资源源里取到，防止再犯。

**涉及范围**：Region `shell.sidebar`、Page `page.subscriptions`；模块
`src/main.rs`（资源源）、`src/pages/subscriptions/mod.rs`（图标颜色）。

## 设计

**根因**：程序只向 GPUI Kit 登记了「默认图标包」（`Assets`，106 个图标），而
代码里用的是完整目录的 `gpui_kit::assets::IconName`，两者的路径对不上。
`icons/refresh-cw-off.svg`、`icons/house.svg`、`icons/rss.svg`、
`icons/route.svg`、`icons/bug.svg` 都不在默认包里，资源加载失败，图标根本不
画——跟颜色无关。

**方案**：默认包只有 106 个图标，而程序用的是完整目录（1830 个），两者的
路径对不上。改登记完整目录（`AllAssets`）太大（约 7 MB 文本），所以只把程序
真正用到、默认包里没有的那几个（Bug / House / RefreshCwOff / Route / Rss）
用 `icon_assets!` 单独嵌进去，资源源先查这几个、再查默认包。

**颜色**：图标用主题的次要文字色 `secondary_foreground`。实测各内置配色下它
跟卡片底色的对比度在 3.62:1～16.74:1 之间，都看得见；次要*背景*色
`secondary` 是卡片自己的底色，用它等于把图标画在底色上，仍然看不见。

**状态归属**：资源源属于应用引导层，放在 `src/main.rs`；不新建模块。

## 编码

- `src/main.rs`：`ExtraIcons` 换成程序真正缺的那几个图标。
- `src/main.rs`：加测试，从源文件里读出所有图标名，逐个断言能取到。

## 测试

- `cargo fmt --check`
- `cargo check`
- `cargo test`
- `cargo clippy --all-targets --all-features -- -D warnings`
- 手动：跑起来看订阅页与侧边栏。

## 文档

- `CHANGELOG.md` 的 Unreleased 加一条。
- 本文件。

## 风险

- 新加的图标若不在默认包里、也没写进 `ExtraIcons`，就不会画出来。测试从源
  文件里读图标名，所以这种漏法会被测试拦下。
- 只嵌了程序用到的图标，完整目录（1830 个，约 7 MB 文本）没有整个打进
  二进制。
