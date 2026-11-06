# 策略组与出口分组的图标

## 目标

策略组（分流策略页的「策略组」）和出口分组（「出口分组」页签）都能选一个图标，
写进内核的 `proxy-groups` 的 `icon` 字段。图标来自离歌的图标包：

- <https://raw.githubusercontent.com/lige47/lige_icon/main/ligeicon.json>
- <https://raw.githubusercontent.com/lige47/lige_icon/main/lige-emby-icon.json>

两个文件合并成一个图标集。图标选择窗口支持搜索，也支持更新图标集。

## 验收标准

- 策略组和出口分组的编辑器里都有「图标」一项，能从图标集里挑一个，也能清掉。
- 挑中的图标写进 `runtime.yaml` 里对应的 `proxy-groups` 条目的 `icon` 字段。
- 图标选择窗口能按名字搜索，也能一键更新图标集（联网下载最新的两个文件）。
- 图标按地址前缀分组：窗口左边列出各组，右边只画所选组的图标。
- 图标没有边框；指针停在图标上时它会放大（悬浮）显示。
- 没有网络时图标集照样能用：两个图标文件随应用发布。
- 图标集更新后，重启应用仍然用新的图标集。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 图标集

两个源文件的格式一样：

```json
{ "name": "离歌图标包", "description": "…", "icons": [ { "name": "lige", "url": "https://…" } ] }
```

合并的规则：

- 先读 `ligeicon.json`，再读 `lige-emby-icon.json`；
- 同名的图标以先读到的为准（两个文件有 54 个同名），所以第一个文件的图标优先；
- 顺序按文件里的顺序，方便按名字找。

图标集随应用发布（`src/config/icons/`），所以第一次启动就有图标可选；联网更新后
的图标集写在程序目录的 `icons.json` 里，优先于随应用发布的那个。

## 数据模型

存的是**图标的地址**，不是名字：内核要的就是地址，图标集换了名字也不影响已经在用的
图标。界面上显示的名字从图标集里按地址查回来；查不到就显示地址本身。

```rust
PolicyGroup { icon: Option<String> }   // 图标地址
NodeGroup   { icon: Option<String> }   // 图标地址
```

数据库 schema 版本 9，给 `node_groups` 和 `policy_groups` 各加一列：

```sql
ALTER TABLE node_groups ADD COLUMN icon TEXT NOT NULL DEFAULT '';
ALTER TABLE policy_groups ADD COLUMN icon TEXT NOT NULL DEFAULT '';
```

## 运行时配置

出口分组和策略组写进 `proxy-groups` 时，有图标就多写一个 `icon` 字段：

```yaml
proxy-groups:
  - name: 流媒体
    type: select
    icon: https://raw.githubusercontent.com/…/Netflix.png
    proxies: [ … ]
```

内置的兜底出口没有图标。

## 界面

图标选择窗口（`src/pages/components/icon_picker.rs`）：

- 上面一行：搜索框 + 「更新图标集」按钮；
- 左边：按地址前缀分的组（全部 + 每个文件夹一组），每组带着它的图标数；
- 右边：所选组的图标网格（虚拟列表，只加载看得见的那些图）；
- 下面：当前选中的图标 + 「清除图标」。

图标没有边框，选中的那一个用淡背景表示；指针停在图标上时它会画得大一些（悬浮在
旁边的图标上面）。

两个编辑器（策略组、出口分组）里的「图标」一项是一个按钮：没有图标时写着「选择
图标」，有图标时显示图标的名字。点它打开图标选择窗口。

分组卡片上，名字后面显示图标和它的名字。

图片是应用自己下载的（存在程序目录的 `icons/` 里），因为桌面版的 GPUI 没有装
HTTP 客户端，框架自带的图片缓存取不到远程图片。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/features/icons/` | 新增：图标集的读取、合并、搜索、更新与缓存 |
| `src/config/icons/` | 新增：随应用发布的两个图标文件 |
| `src/features/node_groups/` | 出口分组多一个图标 |
| `src/features/policy_groups/` | 策略组多一个图标 |
| `src/features/subscription_manager/store.rs` | schema 版本 9：`icon` 列 |
| `src/features/runtime_config/mod.rs` | `proxy-groups` 写 `icon` 字段 |
| `src/pages/components/icon_picker.rs` | 新增：图标选择窗口 |
| `src/pages/policy_groups/groups.rs` | 策略组编辑器与卡片的图标 |
| `src/pages/policy_groups/exits.rs` | 出口分组编辑器与卡片的图标 |

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.policy_groups` | 策略组与出口分组多一个图标；新增图标选择窗口 |
| `page.policy_presets`（预设导入导出） | 预设里的分组带着图标一起进出 |

## 风险

- 图标是远程图片（GitHub 的 raw 地址），第一次看到要下载。框架自带的图片缓存在桌面版
  上用不了（GPUI 没有装 HTTP 客户端），所以图片由 `features/icons` 自己下载并存在程序
  目录的 `icons/` 里；没有网络时图标位置空着，名字照旧显示。
- 图标集有一千多个，网格用虚拟列表，只下载看得见的那些。
- 更新图标集要联网；下载失败时保留原来的图标集，并给出提示。
