# 订阅默认 User-Agent 与单订阅自动更新开关

日期：2026-11-08

## 目标

1. 订阅界面里新订阅的默认 User-Agent 改成 `clash.mate`。
2. 每个订阅能单独设置「自动更新」，关掉之后不跟随全局的「定期更新订阅」策略。

## 现状

- 默认 User-Agent 是 `download::DEFAULT_USER_AGENT`，值为 `yanet-clash subscription-manager`（`src/features/subscription_manager/download.rs`）。
- 全局策略有两个配置项：`subscription-auto-update`（开关）与 `subscription-update-interval`（小时，最小 1），在程序配置页里能改，默认 `false` / `24`。
- **这两个配置项目前只存下来，没有任何定时器读它们**：全局的「定期更新订阅」打开也不会更新任何订阅。设置页上的说明写着「开启后按固定间隔更新已启用订阅」，与实际行为不符。
- 单个订阅没有自己的自动更新设置：`Subscription` 里没有这一项，编辑对话框里也没有这个开关。

所以要让「单订阅不跟随全局策略」有实际意义，这次要把全局的定期更新接上（定时器），并让它按单个订阅的开关分流。

## 验收标准

- 新添加的订阅请求带 `User-Agent: clash.mate`；已经存在的订阅保留自己的 User-Agent，不被改写。
- 添加订阅的输入栏里能看到默认的 User-Agent，并可以在添加时改；编辑对话框里能改单个订阅的 User-Agent。
- 订阅卡片上能看出该订阅不参与自动更新。
- 编辑订阅的对话框里有「自动更新」开关，关掉保存后这个选择被记住，重启程序后仍在。
- 全局「定期更新订阅」打开时：到期的订阅自动更新；全局关闭时：一个都不更新。
- 全局打开时：关掉了自己「自动更新」的订阅不更新，其它订阅照常更新。
- 自动更新失败的订阅不会每分钟重试一次，而是等到下一个间隔再试。

## 影响范围

- 界面：`page.subscriptions`（添加栏、订阅卡片、编辑对话框）。
- 功能：`src/features/subscription_manager/`（模型、存储、自动更新策略）、`src/app.rs`（定时器与调度）。
- 不涉及 `shell.*` 与其它页面。

## 依赖与技术栈

不新增 crate。定时器用 GPUI Kit 已有的 `cx.spawn` 与 `background_executor().timer()`。

## 实施步骤

1. `download::DEFAULT_USER_AGENT` 改成 `clash.mate`。
2. 添加栏加一个 User-Agent 输入框，默认填 `clash.mate`。
3. `Subscription` 加 `auto_update: bool`；数据库加 `auto_update` 列（`user_version` 10，默认 1）；`SubscriptionSettingsPatch` 加 `auto_update: Option<bool>`。
4. 编辑对话框加「自动更新」开关；订阅卡片在关掉时显示「不自动更新」标记。
5. 新增 `src/features/subscription_manager/auto_update.rs`：全局开关 × 单订阅开关 × 是否启用 × 是否到期，得出要更新的订阅 id 列表。纯函数，可测。
6. `src/app.rs` 加定时器：每分钟看一次，到期的订阅走现有的 `update_subscription`。

## 风险与限制

- 自动更新的判定用订阅自己的 `updated_at` 与「上次尝试时间」里较晚的一个，所以失败后要等一个间隔才重试，不会每分钟撞一次服务器。
- 「上次尝试时间」只存在内存里：程序重启后回到由 `updated_at` 决定，失败过的订阅会在启动后立刻重试一次。
- Windows 上没有实机环境，自动更新的网络行为只在 macOS 上验证。

## 实施记录（2026-11-08）

- `download::DEFAULT_USER_AGENT` 从 `yanet-clash subscription-manager` 改成 `clash.mate`；`App::add_subscription` 把空白的 User-Agent 归一成默认值，数据库里不留空串。
- 添加栏加了 User-Agent 输入框，默认填 `clash.mate`。
- `Subscription` 加 `auto_update: bool`，`SubscriptionSettingsPatch` 加 `auto_update: Option<bool>`；数据库加 `auto_update` 列（`user_version` 10，`DEFAULT 1`），旧订阅升级后默认参与自动更新。
- 编辑对话框加「自动更新」开关；订阅卡片在关掉时，名称后面显示一个 `refresh-cw-off` 图标（划掉的刷新），鼠标停上去说明是「不自动更新」。
- 新增 `src/features/subscription_manager/auto_update.rs`：判定规则是纯函数，带 7 个单元测试。
- 新增程序级全局 `AutoUpdateState`（`src/app.rs`）：里面放定时器和「上次尝试时间」。
  - **为什么不在 `App` 里**：每开一个窗口就会有一个新的 `App`（`gpui_kit::open_window` 重新构造模型），定时器放在 `App` 里的话，关窗再开窗会有两个定时器同时更新订阅。新窗口建好时建一个新的定时器替换全局里的，替换会丢掉旧的 `Task`，`Task` 一丢就取消，所以任何时候只有一个定时器。
- `App::build` 里调用 `start_subscription_auto_update`，每 60 秒看一次。

### 实机验证（macOS）

- 数据库迁移：版本 9 → 10，两个已有订阅的 `auto_update` 都是 1，原来的 User-Agent 没被改写。
- 添加栏：`订阅 User-Agent` 输入框的值是 `clash.mate`（读窗口的无障碍树确认）。
- 编辑对话框：有 `自动更新订阅` 开关（读无障碍树确认）。
- 关掉开关保存后，数据库里对应订阅的 `auto_update` 变成 0。
- 定时器唯一性：临时加了一个每次 tick 打一行日志的探针，关窗再开窗后 130 秒里只有 2 次 tick（间隔 60 秒）；两个定时器的话会是 4 次。探针已删除。
- 全局调度（把全局开关打开、间隔设成 1 小时、把两个订阅的更新时间回拨 2 小时）：
  - 全局开 + 单订阅开 → 该订阅被更新（日志「订阅已更新」，`updated_at` 刷新）。
  - 全局开 + 单订阅关 → **没有**被更新，`updated_at` 没动。
  - 全局关 → 两个都没有被更新。
- 验证完把配置和数据库恢复到原样（`application.yaml`、两个订阅的 `updated_at` 与 `auto_update`）。

### 测试

`cargo fmt --check` 通过；`cargo check` 通过；`cargo test` 365 通过 0 失败（1 ignored）；`cargo clippy --all-targets --all-features -- -D warnings` 通过。

### 补充（2026-11-09）

卡片上的标记改成图标：订阅名称后面放一个 `refresh-cw-off`（lucide 的划掉刷新），鼠标停上去有提示「不自动更新」。原来的「不自动更新」文字块去掉了——同一个意思用两处说反而乱。图标元素的 id 带上订阅的 id，否则好几张卡片会撞同一个 id。

图标的颜色一开始用 `muted_foreground`，太暗了根本看不见（实测各配色的对比度只有 2.0～4.5:1，有不少低于 3:1）。改用主题里的次要文字色 `secondary_foreground`：注意不是 `secondary`——后者是**背景**色，而卡片本身就是用它画的，用作图标颜色等于把图标画在底色上，更看不见。换成 `secondary_foreground` 之后，所有内置配色的对比度都在 3.6～16.7:1 之间。

