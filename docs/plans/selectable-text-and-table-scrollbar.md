# 表格里的字能选中复制，表格太宽时有滚动条

## 规划

**目标**

1. 表格里每一格里的字都能**用鼠标选中** ✓，并且能**复制**（⌘C ✓）✓。
2. 表格比窗口宽的时候 ✓，下面有一条**横向滚动条** ✓，拖得动 ✓。

**验收标准**

1. 在连接页、日志页、出口检测页、解锁检测页的表格里 ✓，按住鼠标划一段字 ✓ → 那段字被高亮 ✓ →
   按 ⌘C ✓ → 剪贴板里是那段字 ✓。
2. 连接页的表格有八列 ✓（约 1390 像素 ✓），窗口窄的时候装不下 ✓ → 表格下面有一条横向滚动条 ✓。
3. 表格装得下的时候 ✓（日志页 ✓）→ 下面没有多余的滚动条 ✓。
4. 滚动条的长度和溢出多少成比例 ✓（窗口越窄 ✓，条越短 ✓）。
5. 表格的样子没变 ✓：级别还是彩色的 ✓、日志还是等宽的 ✓、旗子还在 ✓、耗时还是彩色的 ✓。
6. 拖动列宽、排序、筛选都照旧 ✓。

**影响范围**

- `src/app.rs`：窗口的根上多挂一层文字选择的层 ✓（`TextSelectionLayer` ✓）。
- `src/pages/components/data_table.rs`：多一个公用的小工具 ✓（`cell_text` ✓）。
- `src/pages/connections.rs`、`src/pages/logs.rs`、`src/pages/tests/exit_check.rs`、
  `src/pages/tests/unlock_check.rs`：格子里的字改用那个小工具 ✓；连接页的表格加上滚动条常显 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 选字的层没挂对 ✗ → 选不中 ✗ → 所以它必须是根的第一个孩子 ✓。
- 每一格都要有**自己的名字** ✓（`ElementId` ✓）→ 不然选择的时候分不清是哪一格 ✓。
- 彩色的字 ✓、等宽的字 ✓ → 换成可选择的字之后 ✓，样式要另给 ✓（`TextStyleRefinement` ✓）。

**回退**

字改回普通的字 ✓；滚动条那行去掉 ✓。

## 设计

见 `docs/designs/selectable-text-and-table-scrollbar.md` ✓。

## 编码

1. 根上挂上文字选择的层 ✓。
2. 公用的小工具：可选择的字 ✓（带样式 ✓）。
3. 四张表的格子改用它 ✓。
4. 连接页的表格：滚动条常显 ✓。

## 测试

选中和滚动条 ✓ 都是组件自己的行为 ✓ → 没有单元测试 ✓（单元测试测不到 ✓）→ 靠手动看 ✓。

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：在日志页划一段字 ✓、⌘C ✓（剪贴板里就是那段字 ✓）；连接页下面有横向滚动条 ✓；
  窗口拉窄 ✓ → 滚动条变短 ✓；日志页（装得下 ✓）没有多余的滚动条 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/selectable-text-and-table-scrollbar.md`、
  `docs/designs/selectable-text-and-table-scrollbar.md` ✓
