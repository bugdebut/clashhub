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
       └─ 对每个订阅：
            ├─ enabled = false           → 跳过
            ├─ auto_update = false        → 跳过（不跟随全局策略）
            ├─ now - max(updated_at, 上次尝试时间) < 间隔 → 还没到期，跳过
            └─ 到期 → update_subscription(id)
```

「上次尝试时间」记在 `AutoUpdateState` 里，键是订阅 id，值是秒级时间戳。更新成功时 `updated_at` 被刷新，`max` 自然取到较晚的那个；更新失败时 `updated_at` 不动，靠上次尝试时间把重试推开一个间隔。

「上次尝试时间」记在 `App` 的 `auto_update_attempts` 里，键是订阅 id，值是秒级时间戳。更新成功时 `updated_at` 被刷新，`max` 自然取到较晚的那个；更新失败时 `updated_at` 不动，靠上次尝试时间把重试推开一个间隔。

## 4. 判定规则（纯函数）

`auto_update.rs` 提供：

```rust
/// 订阅是否参与自动更新。
pub fn takes_part(subscription: &Subscription) -> bool;

/// 现在是否到了该更新的时候。
pub fn is_due(last_tried: u64, now: u64, interval: Duration) -> bool;

/// 现在要更新的订阅 id。
pub fn due_subscription_ids(
    program_wide: bool,
    subscriptions: &[Subscription],
    attempts: &HashMap<String, u64>,
    now: u64,
    interval: Duration,
) -> Vec<String>;
```

全局开关是总闸：关掉时 `due_subscription_ids` 直接返回空列表。单个订阅的开关只在自己身上生效：关掉时它不参与，但别的订阅照旧。

## 5. 界面

- **添加栏**：链接输入框后面加一个 User-Agent 输入框，默认填 `clash.mate`，留空则用默认值。
- **编辑对话框**：在「启用」开关旁边加「自动更新」开关，说明文字写「关闭后不跟随全局的定期更新策略」。
- **订阅卡片**：关掉了自动更新的订阅，在信息行末尾显示一个灰色标记「不自动更新」，不用打开对话框就能看见。

## 6. 错误与空状态

- 自动更新失败走现有的 `update_subscription` 路径：错误进 `subscriptions.action_error`，同时写进数据库的 `last_error`，日志里有记录。
- 全局开关读不到时（配置损坏）由 `ApplicationSettings` 自己 panic 兜底，与其它设置一致。
- 定时器里的 `this.update` 失败（`App` 已经没了）就结束循环，不刷错误。

## 7. 测试策略

- 判定规则写成纯函数，单元测试覆盖：全局关时为空、单个订阅关掉时被排除、停用的订阅被排除、没到期的不更新、失败后要等一个间隔才重试、手动更新过的不会被马上再更新。
- 存储层加测试：新订阅的 `auto_update` 默认是开；保存后能读回来；旧数据库升级后这一列存在且默认开。
- 界面行为（开关点得动、卡片标记出现）靠实机确认。

## 8. 回退

- 把 `Subscription.auto_update` 与数据库这一列留着不用（迁移不回退，只是多一列），关掉定时器的调用即可回到「不自动更新」。
- 默认 User-Agent 改回 `yanet-clash subscription-manager` 即可。
