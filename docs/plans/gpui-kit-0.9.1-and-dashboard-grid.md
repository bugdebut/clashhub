# 升级 GPUI Kit 到 0.9.1，并把首页改成 GridLayout

## 规划

**目标**

1. 把 GPUI Kit 从 0.9.0 升到 0.9.1。
2. 首页（`page.dashboard`）改成用 `GridLayout` 排布，去掉「Agent 工作流」和
   「模块导航」两个卡片。
3. 流量与内存的信息一直在后台取，不要每次进入页面重新取。
4. 流量图改成折线图（line plot），画出上传速度与下载速度。
5. 「IP 综合报告」「内存占用」「流量信息」是三个独立的 GridItem。

**验收标准**

1. `Cargo.toml` 声明 0.9.1，lockfile 锁到 0.9.1，程序照旧编译、测试通过。
2. 首页是网格排布，三个卡片各占一格，不再有「Agent 工作流」和「模块导航」。
3. 不管在不在首页，内核的流量与内存都在后台取；进入首页立刻就有数据。
4. 流量图是两条折线（上传、下载），纵轴是字节/秒。
5. 三个卡片互不影响：IP 报告可单独刷新，流量与内存持续更新。

**涉及范围**

- Page `page.dashboard`；模块 `Cargo.toml`、`Cargo.lock`、`src/pages/dashboard.rs`、
  `src/pages/components/core_charts.rs`、`src/app.rs`（后台读取的启动时机）、
  `src/features/core_stats/`（读取器）。

## 设计

### 升级 GPUI Kit

0.9.1 是补丁版本，向后兼容。它带来本次需要的东西：**`GridLayout`**（可拖动
可缩放的网格），另外还有表格的 `ColumnFixed::Right` 等。

依赖一起升：`gpui-kit`、`gpui-component`（直接依赖，必须与 `gpui-kit` 同版本，
否则两份组件类型并存）、`gpui-kit-assets`（经重导出，同升同退）。

**版本策略**：`Cargo.toml` 写 `"0.9.1"`，lockfile 锁定。

### 首页的网格

`GridLayout` 的每一项是一个 GridItem，可以拖动和缩放。三个卡片：

- IP 综合报告（原来的 `report_card`）
- 内存占用（新的卡片，装内存图）
- 流量信息（新的卡片，装流量折线图）

**取舍**：用 `GridLayout` 而不是自己排 `flex`：组件已经算好了格子的位置和拖
动，用户自己也能调布局。

### 流量与内存一直在后台取

现在读取器是在 `enter_page` 里启动的（首页也是启动时启动的），所以切走再回来
会重连一次。

**决定**：读取器跟着程序走，不跟页面走——启动时开，一直开。理由：

- 流量和内存是内核的状态，不是页面的状态；页���只是其中一种看法。
- 切到别的页面再回来，曲线是连续的（采样不中断），而不是从零开始。
- 只连一条流，不是每页一条。

**后果**：内核没跑时，读取器会一直重试。这是它该做的——内核起来之后不用
切页面，数据自己就来了。

### 流量改成折线图

**问题**：`LineChart` 只画一条线（`y` 只有一个），而流量要两条线（上传、下载）
画在同一张图上，共用一对坐标轴。

**决定**：用 `AreaChart`，但把填充设成全透明（`opacity(0.)`）。它每个序列画一
条线，共用同一对坐标轴；填充透明之后，看上去就是折线图。

**颜色**：主题的 `chart.1` … `chart.5` 全是蓝色的深浅，两条线分不出来。所以
上传用 `warning`（黄）、下载用 `success`（绿），并在卡片标题下加了一行图例
（色点 + 名字），两条线才对得上。

### 卡片的高度

`GridLayout` 的格子是算出来的高度（`row_height × row_span`），卡片里的内容
比格子高就会压到下一格去。所以卡片改成自己排版：`size_full` + 竖排，标题在上，
图在下面用 `flex_1` 吃掉剩下的空间，图本身 `size_full`。这样卡片永远正好填满
格子，用户拖动格子大小时图跟着变。

### 编码

1. `Cargo.toml` / `Cargo.lock`：升到 0.9.1。
2. `src/app.rs`：读取器只在启动时开，不再跟页面走。
3. `src/features/core_stats/mod.rs`：每次重连都重新读控制器的地址（内核重启
   后可能换了端口）。
4. `src/pages/components/core_charts.rs`：流量图改成两条线的 `AreaChart`（透明
   填充），加图例和颜色的辅助函数。
5. `src/pages/dashboard.rs`：改成 `GridLayout`，三个 GridItem。

## 测试

- `cargo fmt --check`
- `cargo check`
- `cargo test`
- `cargo clippy --all-targets --all-features -- -D warnings`
- 手动：跑起来看首页。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/technology/stack.md`：版本改成 0.9.1
- `docs/ui-map.md`：首页的说明改成网格
- `docs/architecture.md`：说明流量与内存在后台一直读
- 本文件

## 风险

- 0.9.1 是补丁版本，但内部换了默认后端（gpui-pre 0.3.12）和可选的 GPUI Fast
  后端（0.1.14），行为可能有细微差别；跑一遍全部测试和三个页面就能看出来。
- `GridLayout` 是新组件，第一次用，可能有布局上的意外；截图确认。
