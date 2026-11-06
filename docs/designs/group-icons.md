# 设计：策略组与出口分组的图标

## 概念

内核的代理组（`proxy-groups`）可以带一个图标：字段 `icon` 是一个图片的地址，
客户端（mihomo 的界面）自己去取。

所以分组多了一个「图标」：

| 分组 | 图标 |
|---|---|
| 策略组（`page.policy_groups` 的「策略组」页签） | 有 |
| 出口分组（同一页的「出口分组」页签） | 有 |
| 内置兜底出口 | 没有 |

图标来自离歌的图标包，两个文件合并成一个图标集：

- <https://raw.githubusercontent.com/lige47/lige_icon/main/ligeicon.json>
- <https://raw.githubusercontent.com/lige47/lige_icon/main/lige-emby-icon.json>

## 图标集

两个源文件的格式一样：

```json
{ "name": "离歌图标包", "description": "…", "icons": [ { "name": "lige", "url": "https://…" } ] }
```

合并的规则：

1. 先读 `ligeicon.json`，再读 `lige-emby-icon.json`；
2. 同名的图标以先读到的为准（两个文件有 54 个同名），所以第一个文件的图标优先；
3. 顺序按文件里的顺序，方便按名字找。

合并后是 1554 个图标。

## 图标集从哪来

`src/features/icons/` 读它们：

| 函数 | 做什么 |
|---|---|
| `IconSet::bundled()` | 随应用发布的那一份（编译进可执行文件） |
| `icons::load()` | 优先用更新过的那一份，没有就用随应用发布的那一份 |
| `icons::fetch()` | 从两个源下载文件并合并（阻塞，放在线程里跑） |
| `icons::store()` | 把下载的那一份写进程序目录的 `icons.json` |
| `IconSet::search(query)` | 按名字找图标 |

图标集放在全局里（`cx.global::<IconSet>()`），所以页面都能用；更新的时候整个
替换掉。

两个图标文件随应用发布（`src/config/icons/`，约 250 KB），所以第一次启动就有图标
可选，没有网络也能用。

## 图标的图片

图标是远程图片（GitHub 的 raw 地址）。应用自己下载并缓存：

- 图片存在程序目录的 `icons/` 里，文件名是地址的哈希；
- 第一次看到某个图标时下载它，画一个占位块；下载好了再画出来；
- 缓存里有的图标直接画，不用等网络。

框架自带的图片缓存用不了：桌面上的 GPUI 没有装 HTTP 客户端，远程图片取不到
（`No HttpClient available`）。所以图片由 `features/icons` 自己下载。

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

## 界面

图标选择窗口（`src/pages/components/icon_picker.rs`）：

- 上面一行：搜索框 + 「更新图标集」按钮 + 图标集的名字和图标数；
- 左边：按地址前缀分的组（全部 / 常用 / 国家地区 / 代理工具 / 国内应用 / 国外应用 /
  规则图标 / 机场 / Emby），每组带着它的图标数；
- 右边：所选组的图标网格（一行八个，只画看得见的那些）；
- 下面：当前选中的图标 + 「清除图标」；
- 最下面：清除图标 / 取消 / 确定。

图标本身没有边框；选中的那一个用一层淡背景表示。指针停在图标上时，它会画得大一些
（28 → 44 像素）并带一层阴影，像浮在旁边的图标上面。

指针从一个图标移到另一个时，离开的那个图标会先报告「指针不在了」，进来的那个随后
报告「指针在了」。所以离开的处理只在**指针还在原来那个图标上**时才清掉放大的那张，
否则新图标刚放大就被清掉了。

分组来自地址里的文件夹：图标集的地址都在
`…/QuanX-icon-rule/main/icon/` 下面，往下一层就是组：

| 文件夹 | 组名 |
|---|---|
| （没有） | 常用 |
| `01Country` | 国家地区 |
| `02ProxySoftLogo` | 代理工具 |
| `03CNSoft` | 国内应用 |
| `04ProxySoft` | 国外应用 |
| `05icon` | 规则图标 |
| `06jichang` | 机场 |
| `emby` | Emby |

不知道的文件夹用自己的名字当组名。

两个编辑器（策略组、出口分组）里的「图标」一项是一个按钮：没有图标时写着「选择
图标」，有图标时显示图标的名字。点它打开图标选择窗口。

分组卡片上，名字前面画着图标，画得比别处大（22 像素），名字不跟着走（名字在悬停的
提示里）。编辑器里的「图标」那一项画的是图标本身，旁边是它的名字；没有图标时写着
「选择图标」。

图标选择窗口的状态（选中的图标、指针下的图标、搜索的字、更新中的标记）放在窗口
自己的键控状态里；窗口为别的分组再次打开时，选中的图标重新开始（`opened_with` 记着
窗口是带着哪个图标打开的）。

## 与其它部分的关系

- 图标集是全局的，策略组页和出口分组页共用一个选择窗口。
- 预设（导入导出）里的分组带着图标一起进出（`PolicyGroupFile::icon`）。
- 图标只是给内核的，界面上的分组卡片照旧按名字和类型显示，图标是额外的。
