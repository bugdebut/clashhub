# 添加订阅时立刻出现卡片

## 规划

**目标**

在「添加订阅」对话框点「添加」之后，订阅页立刻多一张卡片，显示正在下载；
下载完成后换成正式的订阅卡片，失败时移除占位卡片并说明原因。

**根因**

`add_subscription` 先把 `loading` 置真，然后在后台线程里下载并入库，完成后才
`refresh_subscriptions()` 刷新列表；下载期间列表里没有这一项，页面也没有占位。

**不做的事**

- 不改数据库：订阅仍然是下载成功后才写进 `subscriptions.sqlite3`。
- 不改下载、解析、入库的逻辑。

**验收标准**

1. 点「添加」后订阅页立刻出现一张「下载中」的卡片（名字用链接的域名）。
2. 下载成功：占位卡片消失，正式卡片出现，运行时配置照旧重新生成。
3. 下载失败：占位卡片消失，页面头部说明原因。
4. 可以连续添加多个订阅，每个都有各自的占位卡片，互不取消。
5. 四道门禁通过；占位卡片有渲染测试。

**涉及范围**

- `src/features/subscription_manager/model.rs`（`SubscriptionListState` 加 `pending`）
- `src/app.rs`（`add_subscription`、任务保存方式）
- `src/pages/subscriptions/mod.rs`（占位卡片）
- 页面 ID：`page.subscriptions`

**风险**

- 原来 `_subscription_task` 是一个 `Option<Task>`，第二次添加会把第一次的任务丢掉
  （GPUI 的 `Task` 被丢弃即取消），占位卡片会永远留着；改成 `Vec`。
- 本地文件添加也走 `add_subscription`，同样会有占位卡片（读文件很快）。

## 结果（2026-12-06，Windows x86_64）

- 新增测试 4 个，先确认失败再实现：model 的三个（加/删、域名、本地文件与无法解析的链接）和
  `src/pages/render_tests.rs` 的 `a_subscription_that_is_being_downloaded_has_a_card`——全部通过。
- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`（609 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 未验证：真的下载一次订阅看卡片出现和替换（要跑真的程序）。
