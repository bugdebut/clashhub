# 策略视图页的策略分享：设计

## 组件边界

| 模块 | 负责 |
|---|---|
| `src/features/app_update/mod.rs::policy_share_page` | 只拼一个地址：`https://github.com/<仓库>/issues/new?template=policy_share.yml`。不认识按钮，也不认识浏览器。 |
| `src/pages/policy_groups/view.rs` 的 `policy-share` | 「策略视图」页签工具条上的按钮，点了把地址交给 `cx.open_url`。 |
| `.github/ISSUE_TEMPLATE/policy_share.yml` | 表单本身：要哪几行、哪几项必填、提交前确认什么。 |

## 为什么拼地址的放在 app_update

地址由仓库名决定，而仓库名是程序自更新用的那一份配置（`update-repository`，默认
`bugdebut/clashhub`），读它的函数本来就在 `app_update`。放这里只有一处知道「仓库在哪」；
换仓库时按钮和「检查更新」一起走，不会指向一个不存在的仓库。放在 `policy_groups` 里就得
再读一遍配置，等于两个地方各自猜仓库。

## 状态归属

没有状态。按钮不读策略、不写文件、不发请求。要分享的那份 YAML 是「策略管理 → 导出」写出来
的文件，用户自己在浏览器里贴 —— 程序不替他贴，也不替他筛内容，所以不存在「点一下就把什么
带出去」。

## 数据流

```
点「策略分享」
  → ApplicationSettings::update_repository(cx)   配置里的仓库名（默认 bugdebut/clashhub）
  → app_update::policy_share_page(&repository)   <仓库>/issues/new?template=policy_share.yml
  → cx.open_url(地址)                            交给系统浏览器，之后的步骤程序不管
```

## 空状态与出错

- 仓库名是空或全空白：地址照样成形（`github.com//issues/new`），浏览器会说找不到。不作兜底，
  与「检查更新」同一口径：仓库名是用户在「关于」里自己填的配置，填错了该看得出来。
- 没有默认浏览器时 `cx.open_url` 打不开，它没有返回值，程序也没有提示 —— 与「关于」页上的
  两个链接同一口径。
- 模板文件在仓库里被改名或删掉：GitHub 会退回到一个空白 issue，不会报错。所以按钮里的
  `policy_share.yml` 必须与 `.github/ISSUE_TEMPLATE/` 下的文件名一字不差。

## 宽度

页签上那句说明很长 ✓，而它和三个控件（只看有连接的开关、策略管理、策略分享）在同一行 ✓。
把说明写成一行到底时 ✓，多一个按钮就把它挤出窗口 ✓ —— 真机截图里只剩半个「策略」✓。
现在说明那一栏 `flex_1` + `min_w_0` ✓（占剩下的宽度，写不下就换行 ✓），控件那一栏 `flex_shrink_0` ✓
（永远不进压缩 ✓）。渲染测试抓不住这一条 ✓：测试环境没有字体度量 ✓，文字宽度算出来是零 ✓，
布局照样通过 ✓，所以这一条靠真机截图确认 ✓。

## 测试策略

- 单元测试 `the_policy_is_shared_through_the_issue_template_of_the_repository`：地址的形状，
  以及仓库名两侧的空白不会进地址。
- 渲染测试 `the_policy_view_offers_to_share_the_policy`：点了「策略视图」页签之后按钮在页面上。
- 真机：按钮的位置与外观靠截图确认；**真的点下去会弹出系统浏览器**，那一步没有验证，行为由
  上面两条测试覆盖。

## 不进这次范围

- 程序内直接提交 issue：要 token、要处理登录与失败重试，收益不抵成本。
- 导出时自动抹掉节点名：留什么删什么是用户的事，程序替他删反而可能删掉他特意要分享的东西。
