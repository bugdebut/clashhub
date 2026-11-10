# 移除空页面、把重启按钮放进提示框、测速用转圈、加本地订阅

## 规划

**目标**

四件事：

1. 移除**代理**页和**规则配置**页——它们都只是「尚未实现」的空页面。
2. 节点页提示「有 N 个订阅节点未在内核中找到」时，**重启内核的按钮放进提示框里面**，
   不要挂在提示框外面。
3. 节点页点节点的**测速结果**，重新测这个节点，测试中用一个**转圈的小图标**表示，
   不要用「测试中…」这几个字。
4. 订阅页：两个输入框（链接、User-Agent）上面加 **label**；增加**添加本地订阅**
   （添加本地的配置文件）。

**验收标准**

1. 侧边栏里没有「代理」和「规则配置」，`Page` 里也没有这两个页面；程序照常启动，
   其它页面不受影响。
2. 缺节点的提示是一个整块，提示文字和「重启内核」按钮都在这块里面。
3. 点节点卡片上的延迟，会重新测这个节点（测别的节点不影响它）；测试的时候延迟那里
   是一个转圈的小图标，测完变成新的延迟或错误。
4. 订阅页的输入框上面写着「订阅链接」和「User-Agent」；有一个「添加本地订阅」，
   填一个本地 yaml 文件的路径就能把它加进来；加进来的订阅出现在列表里，点「更新
   订阅」会重新读那个文件。

**涉及范围**

- 模块 `src/pages/mod.rs`、`src/ui/sidebar.rs`：去掉两个页面。
- 模块 `src/pages/proxy.rs`、`src/pages/settings/rules.rs`：删掉。
- 模块 `src/pages/nodes.rs`：提示框里的按钮。
- 模块 `src/pages/components/node_card.rs`：测速中的转圈。
- 模块 `src/pages/subscriptions/mod.rs`：输入框的 label、本地订阅。
- 模块 `src/features/subscription_manager/download.rs`：读本地的订阅文件。

## 设计

### 去掉两个空页面

`Page::Proxy` 和 `Page::Rules` 从枚举、`id()`、`title()`、`render()` 里去掉，侧边栏
的两项去掉，两个文件删掉。`docs/ui-map.md` 和 `ui-regions.json` 里对应的两行也去
掉——它们是页面的登记表，页面没了，登记就该没。

`page.rules` 那一项在「设置」组里，「规则配置」的内容其实是分流策略页（`分流策略`）
在管，所以去掉它不会少掉功能。

### 提示框里的按钮

组件的 `Alert` 只能放一段文字，放不下按钮。所以在节点页自己画一个和 `Alert` 一样
的提示框：同样的底色、边框、图标（警告的三角形），右边多一个按钮。

画的时候用组件同样的颜色（`theme().warning` 掺一点白），所以看起来和旁边的提示是
一套的。节点页有两个这样的提示（「内核未启动」和「缺节点」），都用这一个函数画。

### 测速中的转圈

节点卡片的延迟那一块，测试中的时候不画「测试中…」的字样，画一个 `Spinner`（大小
`Small`），和订阅卡片里「正在更新」用的那个一样。测完还是原来的颜色：快是绿的、
慢是红的。

点击的动作本来就是「重新测这个节点」（`/providers/proxies/{订阅}/{节点}/healthcheck`
），这一次把它明确下来：测的就是这个节点，不是整个订阅。

### 本地订阅

**怎么表示一个本地订阅**：链接那一栏存 `file://` 开头的地址，比如
`file:///Users/me/config.yaml`。这是标准的写法，一眼能看出是本地文件。

**怎么读它**：`fetch_subscription` 看到 `file://` 开头就去读那个文件，不发网络请求。
于是「添加」「更新」「定期更新」对本地订阅都是同一条路——定期更新每一轮都会重新
读一遍那个文件，文件改了，下一轮就生效。

**读出来的东西**：和远程订阅一样过一遍解析（明文 YAML 或者 Base64 的 YAML 都认），
文件名去掉后缀当订阅名（`config.yaml` → `config`）。本地文件没有流量信息（上传、
下载、到期时间），那些是空的。

**界面**：添加栏上面一行是链接和 User-Agent，下面一行是本地文件的路径和「添加本地
订阅」按钮。路径没写 `file://` 的，程序自己补上。

## 编码

1. 删 `src/pages/proxy.rs`、`src/pages/settings/rules.rs`；改 `src/pages/mod.rs`、
   `src/ui/sidebar.rs`。
2. `src/pages/nodes.rs`：加 `warning_banner(message, action)`，两个提示都用它。
3. `src/pages/components/node_card.rs`：测速中画 `Spinner`。
4. `src/features/subscription_manager/download.rs`：
   - `is_local_url(url)`：是不是 `file://`。
   - `local_path(url)`：本地文件路径。
   - `fetch_local_subscription(path)`：读文件、解析、给出名字。
   - `fetch_subscription` 先看是不是本地的。
5. `src/pages/subscriptions/mod.rs`：输入框加 label；加本地路径输入框和按钮。
6. `src/app.rs`：`add_subscription` 不用改（链接是 `file://` 就走本地那条路）。

## 测试

- `download.rs`：
  - `file://` 的链接读的是那个文件，读出来的是订阅内容。
  - 不存在的文件报错，错误里说清楚是哪个文件。
  - 不是 `file://` 的链接还是走网络。
  - 本地订阅的名字是文件名去掉后缀。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 手动：侧边栏没有那两个页面；节点页的提示框里有按钮；点延迟会转圈；订阅页有 label，
  能加一个本地文件。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/ui-map.md`：去掉两个页面；节点页和订阅页的说明
- `ui-regions.json`：去掉两个页面
- `docs/architecture.md`：本地订阅的读法
- 本文件

## 风险

- **去掉页面**：别处要是还引用 `Page::Proxy` 或 `Page::Rules` 就编译不过，编译会
  找出来。页面 id 是对外的东西，登记表和测试一起改。
- **本地订阅的文件被删了**：更新时报错，订阅上记着错误，页面能看见。
- **本地订阅没有流量信息**：那些数字是空的，卡片上不显示。
- **`file://` 的路径里有中文或空格**：路径原样存，读取时不做解码，程序自己写的路径
  读得回来；别人手写的编码过的路径可能读不到。
