# 已经不存在的成员：自动排除，内核照常启动

## 规划

**目标**

策略分组里留着已经删掉的出口分组（或者已经不在的节点）时，内核起不来，那个出口分组也删不掉。
这样的成员要自动排除掉 ✓。

**验收标准**

1. 策略分组里指着已经不存在的出口分组的成员，在程序读策略组时就 gone 了 ✓（数据库里也没了 ✓）。
2. 同样的，指着已经不存在的节点的成员也没了 ✓。
3. 内置的「默认节点」永远是成员，不会被排除 ✓。
4. 删掉一个出口分组，所有指着它的策略分组都不再指着它 ✓。
5. 运行时配置里没有解析不了的成员 ✓，所以内核能启动 ✓。
6. 运行时配置的提醒（成员已经不在了）不再挡住内核启动 ✓——提醒只是提醒 ✓，写不出配置文件
   才是错 ✓。
7. 订阅关掉时，它的节点不算「没了」✓（成员留着 ✓）。

**影响范围**

- `src/features/policy_groups/mod.rs`：`existing_members` ✓（谁还留着 ✓）。
- `src/features/runtime_config/mod.rs`：`regenerate` 的返回值 ✓（提醒和错分开 ✓）、生成代理组
  的顺序 ✓（内置组的名字先知道 ✓）。
- `src/features/mihomo_config/mod.rs`：`regenerate` 的新返回值 ✓。
- `src/app.rs`：读策略组时收拾成员 ✓、删出口分组时把它从策略组里拿掉 ✓、启动内核时的提醒 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 收拾成员是写回数据库的 ✓，所以拿错了就没了 ✓。所以只排除真的没了的东西 ✓：出口分组看
  数据库 ✓，节点看数据库里所有订阅的节点 ✓（关掉的订阅的节点还在 ✓）。
- 提醒不再挡住启动 ✓：配置写不出来还是错 ✓，内核还是起不来 ✓——那种情况说清楚 ✓。

**回退**

`existing_members` 不用了 ✓，提醒又变回错 ✓。

## 设计

见 `docs/designs/stale-members-and-core-start.md` ✓。

## 编码

1. `policy_groups::existing_members` ✓：谁还留着 ✓。
2. 读策略组时用它收拾一遍 ✓，变了就写回去 ✓。
3. 删出口分组时把它从所有策略组里拿掉 ✓。
4. `regenerate` 返回 `Result<Vec<String>, String>` ✓：提醒是提醒 ✓，写不出才是错 ✓。
5. 生成代理组时先知道内置组的名字 ✓（顺序无关 ✓）。

## 测试

- 单元测试：没了的成员被排除 ✓；内置组留着 ✓；没了的成员不进运行时配置 ✓；内置组不在第一
  个也认得 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：删掉数据库里的出口分组 → 程序启动时把它收拾掉 ✓；内核启动没有提醒 ✓；在页面上删
  出口分组 → 策略组里也不再指着它 ✓；内核重新加载配置 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/stale-members-and-core-start.md`、`docs/designs/stale-members-and-core-start.md` ✓
