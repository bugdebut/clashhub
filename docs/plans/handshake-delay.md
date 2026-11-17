# 测试页的「耗时」改成连接的往返时间（和 clash-verge 一样）

## 规划

**问题**

测试页的「耗时」这一列现在量的是 HTTP 请求发出去到**响应头**回来（首字节时间）。这个数字里
混着站点自己回答的快慢（有的站点 200ms，有的 2s），同一批站点之间的差别主要是站点的差别，
不是线路的差别；用户拿它和节点页的「延迟」比也对不上（那边是内核量的线路延迟）。

**目标**

把「耗时」这一列换成**建立连接要多久**：TCP 连接 + 代理开隧道 + 和站点做完 TLS 握手。这和
clash-verge 的延迟测试是同一件事、同一口径（`src-tauri/src/feat/clash.rs::test_delay`：HTTPS
量 TLS 握手的时间，HTTP 量 HEAD 的往返时间），所以两个程序的数字可以互相参照。

**非目标**

- 不改节点页的延迟（那边继续用内核的 `/proxies/{name}/delay` ✓，和 clash-verge 的节点延迟同
  一条路 ✓）。
- 不改出口检测和解锁检测**测什么**（出口地址、地区、CDN 节点、判定仍然靠 HTTP 请求 ✓）。
- 不做「连接时间」和「首字节时间」两列并存（用户选的是 B：整列换掉 ✓）。

**验收标准**

1. 「耗时」这一列是建立连接的时间 ✓：走代理时含 TCP 连接 ✓、代理开隧道 ✓ 和 TLS 握手 ✓。
2. 数值落在 RTT 量级（这条线路约 200–400ms ✓），不随站点快慢波动 ✓。
3. 和节点页的延迟口径接近 ✓，可以横向比较 ✓。
4. 测不到时（站点不应 ✓、握手失败 ✓）这一格是空的 ✓，不拿别的数字凑 ✓。
5. HTTP 的站点（如果有）量的是 HEAD 的往返 ✓，和 clash-verge 一致 ✓。

**涉及范围**

- 新依赖：`rustls`（0.23，ring 提供者 ✓）与 `rustls-native-certs`（0.8）✓ —— 两者都已经在
  依赖树里（reqwest 的 rustls-tls 特性拉进来的 ✓），只是变成直接依赖 ✓，**不新增任何 crate**
  ✓，编译时间和体积基本不变 ✓。
- 新模块 `src/features/handshake/`：连接和握手的时间 ✓，不依赖 GPUI 和 App ✓。
- `src/features/exit_check/mod.rs`、`src/features/unlock_check/mod.rs`：多测一次连接时间 ✓。
- `src/pages/tests/exit_check.rs`、`unlock_check.rs`：「耗时」这一列改用连接时间 ✓。
- 页面 ID、区域 ID 没改 ✓。

**替代方案与为什么不用**

1. **只发一个 TLS ClientHello、等第一个字节**（上一版试过 ✓）：不用 rustls ✓，量的是 1 个
   RTT ✓，比 clash-verge 少算「服务端处理证书」那半程 ✓；但和用户选的 B（完全一致）不同 ✓，
   且数字会偏小 ✓，所以不用 ✓。
2. **继续用 reqwest，量到响应头**：不引新依赖 ✓，但那是首字节时间 ✓，正是要换掉的 ✓。
3. **用内核的 `/proxies/{name}/delay`**：口径和节点页一致 ✓，但那是**按节点**测的 ✓，测试页
   是**按站点**测的 ✓（站点走的出口可能不同 ✓），所以不能用 ✓。

**风险**

- 引入 TLS 依赖：rustls 0.23 是成熟且活跃的 crate ✓（Apache-2.0 OR ISC OR MIT ✓），ring 提供
  者已经在树里 ✓（ISC ✓）✓。
- 握手要验证书 ✓：用系统的证书库 ✓（`rustls-native-certs` ✓）；某个站点的证书不在系统库里
  就会握手失败 ✓ → 那一格是空的 ✓（不影响其它列 ✓）。
- 一次检测要多开一次连接 ✓：出口检测 42 个站点 × 1 次 ✓，解锁检测 154 个服务 × 1 次 ✓，每次
  一个 TLS 握手 ✓（几十到几百毫秒 ✓）；和现在的 HTTP 请求是并行的 4 个 ✓，总时长增加有限 ✓。
- 时间口径变了 ✓：旧的数字（首字节）不再显示 ✓，页面上的「耗时」说明要跟着改 ✓。

**回退**

从 `Cargo.toml` 去掉 `rustls` 与 `rustls-native-certs` ✓，把「耗时」这一列改回首字节时间 ✓
（答案在 git 里 ✓）；没有数据迁移 ✓。

## 设计

见 `docs/designs/handshake-delay.md` ✓。

## 编码

1. `Cargo.toml`：加 `rustls` 与 `rustls-native-certs` ✓。
2. `src/features/handshake/mod.rs`：连接和握手的时间 ✓。
3. 两个检测：多测一次 ✓，把结果放进答案里 ✓。
4. 两个测试页：「耗时」这一列改用连接时间 ✓。

## 测试

- 单元测试：代理地址拆成主机和端口 ✓、地址里的主机名 ✓、http/https 的选择 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：测试页两个标签的「耗时」是连接时间 ✓（和 ping 同一个量级 ✓）。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/technology/stack.md`：rustls 的登记 ✓
- `docs/architecture.md`：新模块的位置 ✓
- `docs/decisions/0032-handshake-delay-with-rustls.md`：这次的取舍 ✓
- `docs/plans/handshake-delay.md`、`docs/designs/handshake-delay.md` ✓
