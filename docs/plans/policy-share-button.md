# 策略视图页加「策略分享」按钮：规划

## 目标

在「分流策略 → 策略视图」页签上给一个按钮，点了在系统浏览器里打开本仓库的「策略分享」issue 模板。

## 验收标准

- 「策略视图」页签的工具条上有「策略分享」按钮 ✓，就在「策略管理」旁边 ✓（那一页正是「导出」所在的地方 ✓）。
- 点下去打开 `<仓库>/issues/new?template=policy_share.yml` ✓，仓库名取配置里的 `update-repository` ✓
  （默认 `bugdebut/clashhub` ✓），与「关于」页用同一个值 ✓，不写死 ✓。
- `.github/ISSUE_TEMPLATE/policy_share.yml` 存在 ✓，文件名与按钮里的 `template=` 一字不差 ✓。
- 按钮不读用户的策略、不写文件、不发请求 ✓ —— 只把地址交给 `cx.open_url` ✓。
- 其余页签（路由规则 / 策略组 / 出口分组）不出现这个按钮 ✓。

## 影响的 ID 与模块

| 项 | 值 |
|---|---|
| shell 区域 | 无 |
| 页面 | `page.policy_groups`（唯一改动的地方） |
| 页面模块 | `src/pages/policy_groups/view.rs`（按钮）、`src/features/app_update/mod.rs`（地址） |
| 文档 | `docs/ui-map.md`、`docs/architecture.md`、`docs/designs/policy-share.md` |
| 测试 | `src/features/app_update/mod.rs` 的单测、`src/pages/render_tests.rs` 的渲染测试 |

## 风险

- 地址写错（模板名、仓库名）→ 浏览器打开 404 或空白 issue ✓。用单测钉住地址形状 ✓，
  但**仓库里那份模板要真的存在** ✓，这一条只能在提交之后才能在网上验证 ✓。
- 用户以为点一下就把策略发出去了 ✓。所以按钮只说「策略分享」✓，内容仍然由用户自己在浏览器里贴 ✓。

## 测试计划

- `cargo test share`：地址形状 ✓、仓库名两侧空白不进地址 ✓。
- 渲染测试：点「策略视图」页签后按钮可见 ✓。
- 真机：截图确认按钮位置 ✓；**不点下去** ✓（会弹出真的浏览器 ✓），点击行为由上面两条覆盖 ✓，
  这一点在交付说明里写明 ✓。

## 文档

- `docs/designs/policy-share.md`：组件边界、数据流、空与错、测试策略。
- `docs/ui-map.md`：`page.policy_groups` 的策略视图一段补按钮。
- `docs/architecture.md`：`features/app_update` 多一句「它也是分享地址的来源」。
- `CHANGELOG.md`：`Unreleased` 一条。
