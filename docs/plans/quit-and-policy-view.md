# 退出时连内核服务一起停 + 策略视图的链路连贯

## 规划

**目标**（用户本轮的两条修正）

1. 「内核管理」页里「运行」区块管的是 mihomo 内核，「内核服务」区块管的是 core-service ✓；
   开关「退出程序时也退出内核服务」的真实语义是**退出 ClashHub 时把 mihomo 和 core-service 一起停掉** ✓
   （现在两个都留着 ✓）。
2. 策略视图的桑基图与全链路要**连贯** ✓（完整的入口→出口链路 ✓，不是碎片 ✓）；
   页面**下方的表格删掉** ✓。

**根因与现状**（读代码与用户自己的数据库查证）

- `src/tray.rs` 的 `stop_the_core_at_quit` ✓：开关打开时给服务发 `stop` ✓ —— 只停了服务跑着的**内核** ✓，
  **服务本身继续跑** ✓ → 就是用户说的「退出后 mihomo 和 core-service 都还在」 ✓。
- 服务端 `core_service/service.rs` 的 `answer_for` 只有 `start` / `stop` / `restart` ✓（外加 macOS 的 `proxy` ✓），
  **没有让服务自己退出的命令** ✓ → 程序没法让服务停下 ✓。
- Windows 的服务是**计划任务** `ClashHubCoreService` ✓（`task_xml` ✓：`AllowStartOnDemand` ✓、
  `ExecutionTimeLimit PT0S` ✓、**没有重启策略** ✓）→ 服务进程一退出，任务就停了 ✓，
  再 `schtasks /Run` 才会再起 ✓ → **退出时不需要管理员** ✓。
- macOS 的服务是 launchd 守护进程 ✓（plist 里 `KeepAlive=true` ✓）→ 进程退出后 launchd 会立刻再拉起 ✓，
  所以 macOS 上要让服务**真的停下** ✓，得让服务自己 `launchctl bootout` ✓（服务本身是 root ✓，不用问密码 ✓）。
- 策略视图 `src/pages/policy_groups/view.rs`：
  - `PolicyGroupsState::only_active()` 的默认值是 **true** ✓（`src/features/policy_groups/mod.rs` ✓）
    → 页面默认只画**有连接的链路** ✓ → 没有连接的那一段被切掉 ✓ → 图是碎的 ✓。
  - `build_flow_from` 里出口分组只画**它当前指向的节点** ✓；出口分组指向的**是另一个分组**时
    （内置的「默认节点」持有的就是出口分组 ✓）就**没有下一跳** ✓ → 链在出口这一层断掉 ✓。
  - 页面下方有 `summary_table` ✓（规则/策略组/出口/连接数的表格 ✓）。
- 用户自己的数据（`%APPDATA%\clashhub\subscriptions.sqlite3` ✓）：
  10 个策略组各持 34 个成员 ✓（`built-in-default-nodes` ✓ + 33 个出口分组 ✓），
  `built-in-default-nodes` 持有 33 个出口分组 ✓，`builtin-fallback` 持有 34 个 ✓
  → **每个策略组都有一条经过「默认节点」的链路** ✓ → 那条链路今天必然断在出口层 ✓。

**验收标准**

1. 开关打开时退出 ClashHub：mihomo **和** core-service 都停 ✓。
2. Windows 上不弹 UAC ✓（服务自己退 ✓，计划任务随之停 ✓）。
3. macOS 上服务自己 `bootout` ✓（launchd 不再拉起 ✓）。
4. 开关关闭时退出：内核与服务都照旧留着 ✓（老行为不变 ✓）。
5. 策略视图默认画**完整链路** ✓（不是只画有连接的那几段 ✓）。
6. 每条链路都从规则**走到节点** ✓（经过分组套分组时不许断 ✓）。
7. 「只看有连接的链路」打开时，留下的也是**整条链** ✓（不是碎片 ✓）。
8. 页面下方的表格**没有** ✓。
9. 四道门禁全绿 ✓。

**受影响 ID**

`page.core` ✓（内核管理页的开关说明 ✓）、`page.policy-groups` ✓（策略视图 tab ✓）。
没有新增页面或区域 ✓，没有改页面 ID ✓。

**改动范围**

| 需求 | 文件 |
|---|---|
| A 服务端 | `src/features/core_service/service.rs`、`src/features/core_service/mod.rs` |
| A 退出路径 | `src/tray.rs`、`src/pages/settings/core.rs`、`src/features/application_config/mod.rs`、`src/config/default.yaml` |
| B 策略视图 | `src/pages/policy_groups/view.rs`、`src/features/policy_groups/mod.rs` |

**风险**

- 服务端 `answer_for` 的签名要改 ✓（Windows 的 `serve` 与 Unix 的 `serve_one` 都跟着改 ✓），
  现有测试 `the_service_answers_over_the_pipe` ✓ 要一起改 ✓。
- macOS 的 `launchctl bootout` **本机无法验证** ✓（CI 只在 macos-latest 上跑 ✓）→ 写成不阻塞的子进程 ✓。
- 策略视图默认画全链 → 图很大 ✓（用户有 10 个策略组 × 34 个出口 ✓）→
  图的高度按**最挤的一列**算 ✓，页面本来就能滚 ✓。

## 设计

见 `docs/designs/quit-and-policy-view.md`。

## 文档

`README.md`、`docs/ui-map.md`、`docs/architecture.md`、`CHANGELOG.md` ✓。
