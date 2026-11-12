# 菜单栏图标的面板：程序配置里开关，面板里精简显示

## 规划

**目标**

1. 程序配置里多几项：点菜单栏图标时弹出的面板里，哪些内容显示、哪些不显示，
   每一项都能单独开关。
2. 点菜单栏图标打开一个面板，里面有 IP 综合报告、流量、内存等信息。
3. 面板里的信息要**精简**——一行一项，不是首页那样的图表和长文。

**验收标准**

1. 程序配置里有一项「菜单栏面板」，下面是 IP 综合报告、流量、内存三个开关。
2. 关掉哪一项，面板里就没有那一项；开着的项还在。
3. 点菜单栏图标弹出面板，再点一次收起；面板在图标下面。
4. 面板里：IP 综合报告一行（地址 + 位置 + 评分）、流量一行（上传/下载速率）、
   内存一行（内核占用）。
5. 面板里的数字跟着内核走（每秒一变）。
6. 改了开关之后，面板不用重启程序就照着办。
7. 面板在主窗口关着的时候也能用（主窗口开着不开着都行）。

**涉及范围**

- 模块 `src/features/panel/mod.rs`（新增）：面板的一项是什么、配置里的键怎么换算。
- 模块 `src/features/application_config/mod.rs`：多一项配置（一个列表）。
- 模块 `src/features/cleanip/mod.rs`：报告的状态挪成全局的（面板是另一个窗口）。
- 模块 `src/panel.rs`（新增）：面板的窗口和内容。
- 模块 `src/tray.rs`：点图标打开面板。
- 模块 `src/pages/settings/application_settings.rs`：配置页里的开关。
- 模块 `src/pages/dashboard.rs`：报告的状态改成读全局的。

## 设计

### 配置怎么写

程序配置（`application.yaml`）里多一项，是一个列表：

```yaml
application:
  panel-items:
    - report
    - traffic
    - memory
```

用列表而不是三个开关，是因为面板里能放什么不止这三样，以后多一样只要多一个词，
不用再加一个配置项。

配置模块只管读写这个字符串列表，不认识「报告」「流量」是什么；换算是面板自己的
事（`features/panel`）。

### 面板的一项

```rust
pub enum PanelItem { Report, Traffic, Memory }
```

每一项有一个键（`report` / `traffic` / `memory`）和一个名字（「IP 综合报告」/
「流量」/「内存」）。配置里不认识的词被忽略；一个词都没有时用全部三项（这样
配置被改坏了，面板也不会是空的）。

### 面板的窗口

点菜单栏图标：

- 面板开着 → 关掉它；
- 面板关着 → 开一个新的窗口。

窗口是 `WindowKind::PopUp`：浮在别的窗口上面，不抢焦点（菜单栏里的面板就该
是这样）。窗口的位置在菜单栏图标的下面——图标的位置从托盘图标自己那里问
（`TrayIcon::rect()`），换算成逻辑坐标后，图标的下边就是面板的上边。问不到
位置时（没有托盘图标）就退到主显示器的右上角。

面板的内容是三行，一项一行：

| 项 | 显示什么 |
| --- | --- |
| IP 综合报告 | 地址 · 位置，评分 |
| 流量 | 上传 xx/s · 下载 xx/s |
| 内存 | 内核占用 xx MB |

这些文字首页上已经有了（`core_charts::traffic_text` / `memory_text`），面板直接
用，不重写。报告那一行要新写：首页上报告是好几行（参考维度、风险检测、场景
适配），面板上只留地址、位置和评分。

### 报告的状态要变成全局的

面板是**另一个窗口**，它没有 `App` 的状态。流量和内存本来就在全局里
（`StatsReader`），报告却放在 `App` 上（每个窗口一份）。

所以把报告的状态挪到全局（`features/cleanip::CleanIpState`），和流量、内存一样。
报告本来就是整个程序一份的东西——它在后台读一次，所有窗口看的是同一份。

### 面板怎么跟着更新

流量和内存每秒变一次，读到新样本时程序会 `refresh_windows()`——所有窗口重画，
面板也在里面，所以面板的数字自己就跟着走，面板不用自己记时间。

### 开关改了以后

开关写进程序配置，面板每次画的时候都去读配置，所以改完开关，下一次打开面板
就是新的样子。面板开着的时候改开关，面板也会跟着变（配置改动会让窗口重画）。

## 编码

1. `src/features/panel/mod.rs`（新增）：
   - `PanelItem`：键、名字、从键换算。
   - `enabled_items(cx)`：配置里开着的有哪些。
   - `set_item_enabled(cx, item, enabled)`：开关一项。
2. `src/features/application_config/mod.rs`：
   - `panel_items(cx)` / `set_panel_items(cx, items)`。
3. `src/config/default.yaml`：加 `panel-items`。
4. `src/features/cleanip/mod.rs`：报告的状态改成全局的。
5. `src/app.rs`、`src/pages/dashboard.rs`：跟着改成读全局的。
6. `src/panel.rs`（新增）：面板的窗口、内容、开关。
7. `src/tray.rs`：点图标开关面板。
8. `src/pages/settings/application_settings.rs`：配置页里的三个开关。

## 测试

- `features/panel`：键和名字对得上；不认识的键被忽略；空的配置给出全部三项。
- `application_config`：这一项能存能读；默认值是三项。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 手动：点图标看面板；关掉一项再看；改开关后重新打开面板。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/ui-map.md`：程序配置页、节点页（报告的状态）
- `docs/architecture.md`：报告的状态是全局的
- 本文件

## 风险

- **面板的位置**：菜单栏图标的坐标是物理像素，窗口的坐标是逻辑像素，靠图标自己的
  大小换算比例（图标的高度是 22 点，固定的）。换算出来的比例不对时，面板会摆在
  奇怪的位置，所以比例要在合理的范围内才用。
- **弹出窗口在 macOS 上不自动收起**：点别的地方不会关掉面板，要再点一次图标。
- **报告挪成全局**：主窗口和面板看的是同一份报告，主窗口刷新报告时面板也会跟着
  变。
