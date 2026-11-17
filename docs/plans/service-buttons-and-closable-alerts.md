# 内核服务装卸按钮、提示可以关掉

## 规划

**目标**

1. 内核管理页能**装上/卸掉**内核服务 ✓（不用等程序自己去装 ✓）。
2. 程序里所有的提示（Alert ✓）都能**手动关掉** ✓。

**验收标准**

1. 内核管理页多一组「内核服务」✓：说清楚服务在不在 ✓、在不在跑 ✓，有两个按钮 ✓。
2. 「安装服务」按一下 ✓ → macOS 问一次管理员密码 ✓ → 服务装上 ✓、起来了 ✓ → 页面说装上了 ✓。
3. 「卸载服务」按一下 ✓ → 再问一次管理员密码 ✓ → 服务卸掉 ✓ → 页面说卸掉了 ✓。
4. 服务在跑的时候卸它 ✓ → 先把内核停下来 ✓（内核是它起的 ✓）。
5. 每个提示条右上角有一个关闭按钮 ✓ → 点了就没了 ✓，别的提示不受影响 ✓。
6. 提示里的内容不会因为关掉而丢掉要紧的东西 ✓（关掉的只是提示 ✓）。

**影响范围**

- `src/features/core_service/mod.rs`：装没装 ✓、卸掉 ✓。
- `src/app.rs`：装卸的动作 ✓、服务的状态 ✓。
- `src/pages/settings/core.rs`：内核管理页多一组 ✓。
- 所有用 `Alert` 的地方 ✓（17 处 ✓）：加关闭按钮 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 卸载服务要管理员密码 ✓ → 再问一次 ✓。
- 关掉提示 ✗ → 提示里的错就没了 ✗ → 所以日志里也留着 ✓（本来就有 ✓）。

**回退**

按钮去掉 ✓；提示回到不能关 ✓。

## 设计

见 `docs/designs/service-buttons-and-closable-alerts.md` ✓。

## 编码

1. 服务：装没装 ✓、卸掉 ✓。
2. 程序：装卸的动作 ✓ + 状态 ✓。
3. 内核管理页：多一组 ✓。
4. 提示：都能关 ✓。

## 测试

- 单元测试：服务的状态 ✓；关掉提示之后它不再出现 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：内核管理页的按钮 ✓；提示能关 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/service-buttons-and-closable-alerts.md`、
  `docs/designs/service-buttons-and-closable-alerts.md` ✓
