# 测试页的并发数（排队还是并行）

## 规划

**目标**

测试页（出口检测、解锁检测）现在固定同时问 4 个站点/服务 ✓，用户要能改 ✓：既能设并发数 ✓，
也能一个一个来（排队 ✓）。

**验收标准**

1. 测试页上有一个能改并发数的控件 ✓，两个标签都有 ✓（同一份设置 ✓）。
2. 并发数是 1 时，一个一个来 ✓（前一个问完才问下一个 ✓）。
3. 并发数改了以后，下一次检测就用新的数 ✓（不用重启程序 ✓）。
4. 并发数记在程序配置里 ✓（下次打开还是这个数 ✓）。
5. 数的范围是 1–16 ✓；写了别的数就用范围内的数 ✓（不让程序起不来 ✓）。

**涉及范围**

- `src/config/default.yaml`：新的一项 `test-concurrency` ✓（默认 4 ✓）。
- `src/features/application_config/mod.rs`：读和写这一项 ✓（范围 1–16 ✓）。
- `src/features/exit_check/mod.rs`、`unlock_check/mod.rs`：并发数由外面给 ✓（不再是写死的 4 ✓）。
- `src/app.rs`：开始检测时读设置 ✓。
- `src/pages/tests/mod.rs`：两个标签共用的控件 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 并发数太大时，机器和网络会被压到 ✓（所以范围到 16 就好 ✓）。
- 排队时检测要久很多 ✓（出口检测 42 个站点 × 约 0.5 秒 ≈ 20 秒 ✓；解锁检测 154 个服务更久
  ✓）——这是排队本来的意思 ✓。

## 设计

见 `docs/designs/test-concurrency.md` ✓。

## 编码

1. `default.yaml` 与 `application_config`：新的一项 ✓。
2. 两个检测：`run()` 收下并发数 ✓。
3. `app.rs`：开始检测时读设置 ✓。
4. `tests/mod.rs`：共用的下拉控件 ✓（排队 / 2 / 4 / 8 ✓），两个标签用它 ✓。

## 测试

- 单元测试：并发数的默认值 ✓、范围外的值被夹住 ✓、存下来再读回来 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：改成 1 以后检测是一个一个来 ✓；改成 8 以后快一些 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/test-concurrency.md`、`docs/designs/test-concurrency.md` ✓
