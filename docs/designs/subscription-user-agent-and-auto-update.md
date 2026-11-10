# 订阅默认 User-Agent 与单订阅自动更新开关：设计

## 1. 组件边界

| 模块 | 职责 |
| --- | --- |
| `src/features/subscription_manager/download.rs` | 请求用的默认 User-Agent |
| `src/features/subscription_manager/model.rs` | `Subscription.auto_update` 与 `SubscriptionSettingsPatch.auto_update` |
| `src/features/subscription_manager/store.rs` | `auto_update` 列的迁移、读写 |
| `src/features/subscription_manager/auto_update.rs` | 自动更新的判定规则（纯函数） |
| `src/app.rs` | 定时器与它归属的状态 |
| `src/pages/subscriptions/mod.rs` | 添加栏、卡片、编辑对话框 |

判定规则单独放一个模块，是因为它是这个功能里唯一有分支的部分，其余都是存与取。

## 2. 状态归属

| 状态 | 归属 | 生命周期 |
| --- | --- | --- |
| `Subscription.auto_update: bool` | 数据库 `subscriptions.auto_update` | 跟随订阅 |
| 全局开关 `subscription-auto-update` | 程序配置（已有） | 跟随程序配置 |
| 全局间隔 `subscription-update-interval` | 程序配置（已有） | 跟随程序配置 |
| 定时器与上次尝试时间 | `AutoUpdateState`（程序级全局） | 跟随程序 |

`auto_update` 用 `INTEGER NOT NULL DEFAULT 1`，所以旧数据库升级后已有订阅默认参与自动更新，跟「新增的订阅默认跟随全局策略」一致。

### 为什么定时器放在程序级全局里

主窗口可以关掉再打开，而**每开一个窗口就会有一个新的 `App`**（`gpui_kit::open_window` 会重新构造模型）。定时器如果放在 `App` 里，关窗再开窗就会有两个定时器同时更新订阅。

所以定时器归程序所有，放在 `src/app.rs` 的 `AutoUpdateState` 全局里：

- 新窗口建好时建一个新的定时器，**替换**全局里的那个。替换会把旧的丢掉，`Task` 一丢就取消，所以任何时候只有一个定时器在跑。
- 「上次尝试时间」也放在全局里，换窗口时不丢。

实测：关窗再开窗后 130 秒里只出现 2 次 tick（间隔 60 秒），说明只有一个定时器；两个的话会是 4 次。

## 3. 数据流与时序

```text
添加订阅
  └─ 添加栏的 User-Agent 输入框（默认 clash.mate）
       └─ 为空 → 用 download::DEFAULT_USER_AGENT
            └─ store.add(url, user_agent) 写进数据库

编辑订阅
  └─ 编辑对话框的「自动更新」开关
       └─ SubscriptionSettingsPatch.auto_update
            └─ store.update_settings 写回数据库

自动更新（每分钟看一次）
  └─ 全局开关关 → 什么都不做
  └─ 全局开关开
       ├─ 距离上一轮还没过间隔 → 什么都不做
       └─ 到期 → 跑一轮：
            ├─ 这一轮的成员（enabled 且 auto_update 的订阅）
            ├─ 记下这一轮开始的时间
            └─ 每个成员一个线程去下载，收齐后统一刷新列表、统一重生成运行时配置
```

这一轮的时间记在数据库的 `auto_update_rounds` 表里（`ran_at`），不是每个订阅各记一个。手动更新某个订阅不动这个时间，所以手动更新不会把整轮推后。

「上次尝试时间」是旧的逐个计时的做法，已经去掉：现在整轮只有一个时钟，某一轮失败了也要等下一个间隔，所以不需要额外的重试记录。

## 4. 判定规则（纯函数）

`auto_update.rs` 提供：

```rust
/// 订阅是否参与自动更新。
pub fn takes_part(subscription: &Subscription) -> bool;

/// 这一轮的成员是哪些订阅。
pub fn round_members(program_wide: bool, subscriptions: &[Subscription]) -> Vec<String>;

/// 这一轮现在该不该跑。
pub fn round_due(
    program_wide: bool,
    last_ran_at: Option<u64>,
    now: u64,
    interval: Duration,
) -> bool;
```

全局开关是总闸：关掉时 `round_members` 返回空列表，`round_due` 返回假。单个订阅的开关只在自己身上生效：关掉时它不参与这一轮，但别的订阅照旧。

`last_ran_at` 是 `None` 时（还没跑过）表示该跑了。

## 5. 界面

- **添加栏**：链接输入框后面加一个 User-Agent 输入框，默认填 `clash.mate`，留空则用默认值。
- **编辑对话框**：在「启用」开关旁边加「自动更新」开关，说明文字写「关闭后不参加整体的定期更新」。
- **订阅卡片**：关掉了自动更新的订阅，在信息行末尾显示一个灰色标记「不自动更新」，不用打开对话框就能看见。
- **设置页**：「定期更新」的说明写「开启后按固定间隔，把所有开启了自动更新的订阅一起更新一遍。」

## 6. 错误与空状态

- 自动更新失败走 `update_subscriptions_in_round` 路径：错误进 `subscriptions.action_error`（第一个失败的），同时写进数据库的 `last_error`，日志里有记录。
- 全局开关读不到时（配置损坏）由 `ApplicationSettings` 自己 panic 兜底，与其它设置一致。
- 定时器里的 `this.update` 失败（`App` 已经没了）就结束循环，不刷错误。

## 7. 测试策略

- 判定规则写成纯函数，单元测试覆盖：全局关时没有成员、单个订阅关掉时被排除、停用的订阅被排除、没跑过时该跑、刚跑过不该跑、过了间隔该跑。
- 存储层加测试：新订阅的 `auto_update` 默认是开；保存后能读回来；旧数据库升级后这一列存在且默认开；这一轮的时间能存能读、重启后还在。
- 界面行为（开关点得动、卡片标记出现）靠实机确认。

## 8. 回退

- 把 `Subscription.auto_update` 与数据库这一列留着不用（迁移不回退，只是多一列），关掉定时器的调用即可回到「不自动更新」。
- 默认 User-Agent 改回 `yanet-clash subscription-manager` 即可。
