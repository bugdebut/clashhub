# 0032：测试页的延迟用 rustls 自己握手来量

## 背景

测试页的「耗时」这一列原来量的是 HTTP 请求发出去到响应头回来（首字节时间）。这个数字里混着
站点自己回答的快慢：同一批站点里有的 200ms、有的 2s，差别主要来自站点而不是线路；和节点页的
「延迟」（内核量的线路延迟）也对不上。

用户要的是线路的往返时间，参照的是 clash-verge-rev 的延迟测试：它的 `src-tauri/src/feat/
clash.rs::test_delay` 不走内核的 `/proxies/{name}/delay`，而是自己连、用 rustls 做一次完整
的 TLS 握手，量到握手结束为止（注释写的是 `HTTPS: measures TLS handshake time. HTTP:
measures HEAD round-trip time.`）；只有节点列表里的延迟才走内核接口。

要照这个口径做，就得在程序里自己做 TLS 握手，也就是直接依赖 rustls。

## 决策

1. 直接依赖 `rustls = { version = "0.23", default-features = false, features = ["ring",
   "std", "tls12"] }` 与 `rustls-native-certs = "0.8"`。两者都已经在依赖树里（reqwest 的
   `rustls-tls` 特性拉进来的），只是变成直接依赖：**没有新增任何 crate**，编译时间和体积基本
   不变。
2. 新的功能模块 `src/features/handshake/` 做这件事：对外只有 `connection_time(proxy, url)`，
   rustls 的类型不出模块。模块不依赖 GPUI 和 App。
3. 计时从「开始连代理」之前起，到 TLS 握手（或 HEAD 的第一个字节）止，口径与 clash-verge 一致。
4. 证书用系统证书库（`rustls-native-certs`），读一次就留着；某个站点的证书不在库里，握手就
   失败，那一格留空，不拿别的数字凑。
5. 出口检测和解锁检测各多测一次连接时间，结果放进答案里（`Probe.handshake` /
   `Verdict.handshake`）；其它列（出口地址、地区、CDN 节点、判定）仍然来自 HTTP 请求。

## 候选方案与后果

- **只发一个 TLS ClientHello、等第一个字节**（上一版试过）：不用 rustls，量的是 1 个 RTT，
  比 clash-verge 少算「服务端签名证书」那半程，数字偏小；和用户选的 B（完全一致）不符，因此
  不采用。
- **继续用 reqwest，量到响应头**：不引新依赖，但那是首字节时间，正是要换掉的，因此不采用。
- **用内核的 `/proxies/{name}/delay`**：和节点页口径一致，但那是按节点测的；测试页是按站点测
  的（站点走的出口可能不同），因此不能用。
- **采用本决策**：口径与 clash-verge 一致，数值落在 RTT 量级（实测 20–800ms，多数 250–400ms），
  可以和节点页的延迟横向比较；代价是直接依赖了 TLS 库。

## 验证

- `cargo fmt --check`、`cargo check --all-targets`、`cargo clippy --all-targets --all-features
  -- -D warnings`、`cargo test`：均退出码 0（519 个测试通过）。
- `cargo tree -i rustls`：只有一个 rustls 0.23.46 实例（与 reqwest 共用）。
- `git diff Cargo.lock`：只多了本项目的两个直接依赖，没有任何新 crate。
- 运行应用：出口检测的「耗时」是 246–807ms（同一批站点差别很小 ✓），解锁检测是 21–2289ms ✓。

## 回退

从 `Cargo.toml` 去掉 `rustls` 与 `rustls-native-certs`，把两个检测里的 `handshake` 改回
`elapsed`（首字节时间），删掉 `src/features/handshake/`。没有数据迁移，用户配置不受影响。

## 关联

- `docs/technology/stack.md`（rustls 与 rustls-native-certs 登记）
- `docs/plans/handshake-delay.md`
- `docs/designs/handshake-delay.md`
- `docs/architecture.md`（新模块的位置）
