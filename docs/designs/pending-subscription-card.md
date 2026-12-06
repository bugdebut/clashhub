# 设计：添加订阅时的占位卡片

## 状态

`SubscriptionListState` 加一个字段：

```rust
pub pending: Vec<PendingSubscription>
```

`PendingSubscription { id, url }`：`id` 是本次添加的唯一标识（进程内自增），
`url` 是用户填的链接（或本地文件的 `local://` 地址）。它只在内存里，不进数据库。

两个方法（纯逻辑，可单测）：

- `begin_pending(url) -> id`：加一项，返回 id。
- `finish_pending(id)`：按 id 移除。

`display_name()`：链接的域名（`https://a.example.com/x` → `a.example.com`），
解析不出域名就用链接本身；本地文件用文件名。

## 数据流

1. 对话框点「添加」→ `add_subscription(url, user_agent, cx)`：
   `begin_pending` → 关对话框 → `cx.notify()`（卡片立刻出现）。
2. 后台线程：下载 → 解析 → `store.add` → 通道回传结果。
3. `cx.spawn` 轮询到结果：
   - 成功：`finish_pending` → `refresh_subscriptions()` → `regenerate_runtime` → 跳到订阅页。
   - 失败：`finish_pending` → `page_problem` 写原因 → 写日志 → 跳到订阅页。
   - 通道断了（任务意外中断）：`finish_pending` → `page_problem`。
4. 任务保存：`_subscription_task: Option<Task<()>>` 改成 `_subscription_tasks: Vec<Task<()>>`，
   每次添加/更新 `push` 一个；没有在途工作时（`pending` 空且没有 `busy_ids`）先清空。

## 界面

- 卡片网格里，占位卡片排在正式卡片前面（新加的在最上面）。
- 占位卡片：和正式卡片同样的外框；标题是域名；一行转圈 + 「下载中…」；没有右键菜单和按钮。
- 空状态：`items` 和 `pending` 都空且不在加载时才显示「暂无订阅」。

## 错误与空状态

- 下载失败：占位卡片移除，原因写在页面头部（沿用 `page_problem`），日志照旧。
- 数据库不可用：和现在一样，`page_problem` 写「订阅数据库不可用」，不产生占位卡片。

## 测试策略

- 单测：`begin_pending`/`finish_pending`/`display_name`（域名、本地文件、解析不出域名）。
- 渲染测试：`pending` 有一项时，订阅页画得出「下载中」的卡片；空状态不出现。
