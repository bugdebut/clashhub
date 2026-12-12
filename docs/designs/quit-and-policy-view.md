# 设计：退出时连内核服务一起停 + 策略视图的链路连贯

## A. 退出语义

### 服务端多一条命令：`quit`

`core_service/service.rs` 的 `answer_for` 现在只回一句话 ✓；它还要说**答完之后服务怎么办** ✓：

```rust
/// What the service does after it has answered ✓.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Afterwards {
    /// The service keeps running ✓.
    Stay,
    /// The service stops itself ✓ once the answer is written ✓.
    Stop,
}
```

- `answer_for(command, data_dir) -> (String, Afterwards)` ✓。
- `quit` 的做法 ✓：**先停内核** ✓（`stop_core` ✓），**再让服务自己退出** ✓。
- 顺序很重要 ✓：内核先停 ✓ → 答话写回去 ✓ → 服务才退出 ✓ → 客户端拿到的答案一定是可信的 ✓。

### 两套收尾

- **Windows** `serve` ✓：答话写回去并 flush 之后 ✓，若 Afterwards 是 Stop ✓ 就从循环里返回 ✓ →
  服务进程退出 ✓ → 计划任务（没有重启策略 ✓）随之停下 ✓ → **不需要管理员** ✓。
- **macOS** `run_over_socket` ✓：`serve_one` 回来 Stop ✓ 就跳出循环 ✓，
  接着**服务自己把自己从 launchd 里摘出来** ✓（`launchctl bootout system/com.clashhub.core` ✓）：
  - 服务本身是 root ✓ → 不用问密码 ✓；
  - plist 留在 `/Library/LaunchDaemons` ✓ → 下次「启动服务」重新 bootstrap ✓（`install` ✓）✓；
  - 不用等它 ✓（等就会和 launchd 互相等 ✓）→ 起一个子进程就走 ✓；
  - launchd 的 KeepAlive 至少要等几秒才会再拉起 ✓，bootout 早就到了 ✓。

### 客户端

- `core_service::send(data_dir, "quit")` ✓（已有的 `send` ✓，只是多一条命令 ✓）。
- `tray.rs` 的退出路径 ✓：
  1. 服务在跑 ✓ → 发 `quit` ✓（**服务把内核停掉，再自己退出** ✓）；
  2. 程序自己起的内核 ✓ → 照旧用 `process::stop_recorded` 停 ✓（服务不在时才轮到它 ✓）；
  3. 每一步都有上界 ✓（服务答话可能要 5 秒 ✓ → 等 10 秒 ✓），退出不挂住 ✓。

### 文案

- 开关的名字不动 ✓（用户是照着它找的 ✓），**说明**改成实话 ✓：
  「打开之后，退出 ClashHub 时会把内核和内核服务一起停掉：服务先停掉它跑着的内核，再自己退出。」
- `application_config::stop_core_on_quit` 的注释 ✓ 与 `config/default.yaml` 的行尾注释 ✓ 一起改 ✓。

## B. 策略视图

### 默认画完整链路

- `PolicyGroupsState::only_active()` 的默认值 **true → false** ✓：
  页面默认是**全链** ✓，开关「只看有连接的链路」留着 ✓（想看实时流量的人自己打开 ✓）。

### 每条链都走到节点

- 出口分组可能持有**别的分组** ✓（内置的「默认节点」持有的就是出口分组 ✓），
  所以它当前指向的成员**可能是一个分组** ✓ → 今天的图在这里**断掉** ✓。
- 新的做法 ✓：**顺着看下去** ✓，直到看见节点为止 ✓（`picked_node` ✓）：
  - 指向的是节点 ✓ → 就是它 ✓；
  - 指向的是另一个出口分组 ✓ → 看那个分组指向什么 ✓（最多看几层 ✓，防环 ✓）。
- 于是链路永远是 **规则 → 策略组 → 出口分组 → 节点** ✓，四列 ✓，**列是对齐的** ✓。
- 出口分组指向的**那个分组**的名字照旧写在它下面 ✓（值那一行 ✓）与 tooltip 里 ✓ → 信息没丢 ✓。

### 过滤时也留整条链

- `only_active_flow` 现在只留**带连接的链接** ✓ → 图是碎的 ✓。
- 新的做法 ✓：
  1. 带连接的链接是**活的** ✓；
  2. 与活的节点相接的链接也是活的 ✓（迭代到不再变 ✓）；
  3. 于是活着的策略组带着它**全部的出口分组与节点**一起留下 ✓ → **整条链** ✓。

### 图的高度

- 全链有 35 个出口 ✓，挤在一列里 ✓ → 名字会叠在一起 ✓。
- 所以图的高度按**最挤的一列**算 ✓（每行 36 像素 ✓，最少 520 ✓），页面本来就能滚 ✓。

### 删掉下方的表格

- `summary_table` / `SummaryDelegate` / `SummaryRow` / `summary_rows` / `SUMMARY_COLUMNS` **全部删掉** ✓，
  连同只给它用的 import ✓（`DataTable` `TableState` `TableDelegate` `Column` `ColumnSort` `Size` `cell_text`
  `ShellDelegate` `TableColumn` `TableControls` `TableShell` `measure_text_width` ✓）。
- 图例 ✓ 与计数 ✓（`summary` ✓）留着 ✓，**放在图上面** ✓（图很高 ✓，放在下面会被 flex 挤没 ✓）。

## 测试

- 服务端：
  - `quit` 之后服务**确实退出** ✓（Windows 上跑一遍管道 ✓：答话之后管道不再有人听 ✓）；
  - 别的命令**不会**让服务退出 ✓（现有的 `the_service_answers_over_the_pipe` 改掉签名 ✓）。
- 策略视图：
  - 出口分组指向另一个分组时，链**不断** ✓（末端还是节点 ✓）；
  - 过滤之后留下的是**整条链** ✓；
  - 没有表格了 ✓（`summary_rows` 的测试删掉 ✓）。
- 门禁：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、`cargo clippy --all-targets --all-features -- -D warnings` ✓。

## 文件归属（本轮串行改，不并行）

| 谁 | 独占的文件 |
|---|---|
| A 服务端 | `src/features/core_service/service.rs`、`src/features/core_service/mod.rs` |
| A 退出路径 | `src/tray.rs`、`src/pages/settings/core.rs`、`src/features/application_config/mod.rs`、`src/config/default.yaml` |
| B 策略视图 | `src/pages/policy_groups/view.rs`、`src/features/policy_groups/mod.rs` |
