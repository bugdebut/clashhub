# Changelog

All notable project changes are documented here. Commits made by an agent add
an entry under `Unreleased` and carry the `Co-Authored-By: Claude Code` commit
trailer.

## Unreleased

- 状态栏显示开关和状态了 ✓：左边是 TUN 和系统代理的开关与「开/关」状态（和设置页写的是同一套）✓，右边是 IP 评分、内核内存占用和上传下载速率 ✓。

- 连接页可以右键断开连接了 ✓：在表格里右键一行点「断开连接」，程序让内核关掉这条连接（`DELETE /connections/<id>`）✓，失败的原因写进日志 ✓。

- 需要真内核的测试在没装内核的机器上会跳过 ✓：以前内核不存在时仍然返回路径，测试没有跳过而是硬跑，GitHub 的 macOS runner 上因此有 7 个测试失败；现在没装内核时这些测试跳过，装了内核的机器照旧真跑 ✓。

- 构建用的 GitHub Actions 升到 Node 24 的版本 ✓：`actions/checkout@v5`、`actions/upload-artifact@v6`，不再提示 Node.js 20 已弃用 ✓。
- 构建产物发到 Release 了 ✓：每次 `main` 更新都会更新版本对应的那个 Release（标签 `v<版本号>`，同名文件覆盖）✓，里面是 Windows x86_64 的 zip 和 macOS 应用包的 zip ✓。

- 策略组可以批量加成员了 ✓：编辑框的候选列表能勾选多个，点「添加所选」一次加入 ✓；出口分组页能勾选多个分组，点「添加到策略组…」选一个或多个策略组一起加进去 ✓；现有的策略组在启动时自动补上所有出口分组（内置的「默认节点」自己就装着它们，不动）✓。

- 安装和卸载内核服务时显示状态 ✓：内核管理页的「内核服务 → 状态」在操作期间显示「安装中… / 卸载中…」，不再显示操作之前读到的「没装上 / 已装上」；按钮照旧转圈并禁用 ✓。

- 内核服务在 Windows 上能连上了 ✓：提权助手建的命名管道是高完整性级别，程序自己（普通权限）写不进去，报「拒绝访问」，启动内核和卸载服务都被卡住；现在管道带明确的安全描述符——允许当前用户、系统和管理员使用，并把完整性级别标成中等——程序能和助手说话，内核由助手以管理员权限启动 ✓。

- 问系统时不再弹黑窗口 ✓：`schtasks /Query`、`schtasks /Run` 和系统代理读注册表的 `reg` 都改成不弹控制台窗口的启动方式 ✓（后台读内核服务状态从每 5 秒改成每 10 秒）✓。
- 运行时配置的提醒不再显示在界面上 ✓：出口分组没有匹配的节点这类提醒只写进程序日志 ✓，页面只显示配置真的写不了时的错误 ✓。

- 内核管理页不再把窗口卡死 ✓：页面每画一帧都去问系统「内核服务装没装、在不在跑」，
  在 Windows 上这要启动一次 `schtasks` 并等它结束，一帧里要问二十多次，窗口每 6 秒才画一帧 ✓。
  现在状态由后台线程每 5 秒读一次，页面只读状态 ✓；装/卸服务后立刻再读 ✓。
  顺带加了卡死监视器：主线程被占住超过 200 毫秒会写进日志 ✓，和一条回归测试——
  任何页面在绘制时都不许问系统 ✓。

- Windows 上开 TUN 内核也能起了 ✓：程序注册一个最高权限的计划任务（装的时候弹一次 UAC）✓，之后由它以管理员权限起内核 ✓，停止也走它（普通权限停不了提权的内核）✓。助手用命名管道跟程序说话 ✓，只认 start / stop / restart 三个命令 ✓；任务只注册一次，第二次启动不再弹 UAC ✓。

- 默认配置换成脚本产出的那一份 ✓：本机代理端口 7894 ✓、日志级别 warning ✓、IPv6 关 ✓、路由标记 6666 ✓、外部面板 zashboard ✓、geo 自动更新 ✓（ASN 用脚本里的地址）✓；DNS 整段按脚本（fake-ip、白名单、两个 DoH 的 fallback、三条 nameserver-policy）✓；TUN 除开关外按脚本 ✓（默认仍然关）✓；NTP 用 ntp.aliyun.com ✓；嗅探（sniffer）整段按脚本 ✓；默认策略多一条 `GEOIP,private,直连,no-resolve` ✓。系统代理的默认地址跟着改成 127.0.0.1:7894 ✓。

- 系统代理的 PAC 模式修好了 ✓：`matches` 原来查 `ProxyEnable` 却在输出里找 `AutoConfigURL`，
  开着 PAC 时永远判成「不匹配」（守卫每个间隔都重写一遍）✓；写进 `AutoConfigURL` 的地址原来不是
  合法的文件地址（`file://C:\…`），现在是 `file:///C:/…` ✓；固定地址和 PAC 不再同时生效 ✓；
  关掉系统代理时 PAC 文件也不再留着（原来关掉后系统还在走 PAC）✓。关掉时不动别的程序的 PAC ✓，
  系统代理和 TUN 互不影响 ✓。

- 交出去的程序按体积编译 ✓：release 用 `lto = "fat"`、`codegen-units = 1`、
  `strip = "symbols"`、`opt-level = "s"` ✓，Windows 的 exe 从 49.9 MB 降到 32.1 MB（−36%）✓，
  构建时间从约 9 分钟变成约 26 分钟 ✓。

- GitHub Actions 每次 `main` 更新都构建 Windows 和 macOS 的可运行程序 ✓：产物是
  `ClashHub-<版本>-windows-x86_64.zip` 和 `ClashHub.app` ✓（`.github/workflows/build.yml`）✓，
  不发 Release ✓。

- 记窗口大小时不再向系统查窗口位置 ✓：改用窗口自己缓存的尺寸（`window.bounds()`）✓，
  窗口销毁过程中不再往日志里写「failed to get window placement」✓；窗口最大化时记住的是
  最大化后的大小 ✓。

- 程序日志不再写框架的窗口句柄噪音 ✓：内核窗口销毁后系统还在给它发事件，GPUI 会写
  「无效的窗口句柄」「window not found」「unable to get cursor position」这类 ERROR ✓，
  它们与程序无关，按 Windows 的错误码过滤掉 ✓，其它框架错误照旧写 ✓。
- Windows 上程序日志的时间是本地时间了 ✓（原来是 UTC，比本地早 8 小时）✓，按本地午夜轮转 ✓。

- 主窗口的大小按屏幕算了 ✓：第一次打开取屏幕的 80%（不超过 1600×1000，不小于 720×640）并居中 ✓；
  用户调过的大小会记住（写进程序配置）✓，下次打开用它，屏幕变小时按屏幕缩小 ✓。

- 添加订阅时卡片立刻出现 ✓：点完「添加」订阅页就多一张「下载中」的卡片（名字是链接的域名）✓，
  下载完换成正式卡片 ✓，失败则移除并说明原因 ✓。可以连续添加多个，每个都有自己的卡片 ✓。

- GPUI Kit 升到 0.12.0 ✓：底层换成 gpui-pre 0.3.15 和 GPUI Fast 0.1.20 ✓；项目用到的 API 都在
  破坏性改动之外 ✓，代码一行没改 ✓，四道门禁通过 ✓。

- 托盘图标右键只弹菜单、左键才开面板 ✓：原来左右键都会开面板，面板一出现菜单就被顶掉，
  右键菜单里的「退出」点不到。

- 内核在 Windows 上不再弹黑色命令行窗口 ✓：起内核、校验配置、读版本都不开控制台 ✓。
  Windows 上也能核对内核进程的身份并停掉它了 ✓（原来靠 `ps` 和 `kill`，Windows 没有，
  内核一启动就被判成「已退出」）✓。
- 切换到内核管理页不再卡 ✓：版本和内核状态在后台线程里读 ✓，页面先用已有的值 ✓。

- 程序在 Windows 上能编译、能跑测试、能出包了 ✓：给 Unix/macOS 专用的代码加了平台门 ✓
  （内核提权服务 ✓、本地套接字的 `Unix` 分支 ✓、托盘图标 ✓），macOS 的行为没变 ✓。
  顺手把放错在 Linux 模块里的 Windows 系统代理比对函数 ✓ 挪回了 Windows 模块 ✓
  （Linux 那边因此少了一个重复定义 ✓）。

- 程序改名了 ✓：现在叫 ClashHub ✓。Cargo 包 ✓、可执行文件 ✓、macOS 的程序包 ✓
  （`dist/ClashHub.app` ✓）、bundle id ✓、界面上的名字 ✓、托盘提示 ✓、
  数据目录 ✓、日志文件名 ✓、Windows 的管道 ✓、内核服务的标签 ✓、
  查新版的仓库 ✓、User-Agent ✓、Linux 的桌面项 ✓，都换了名字 ✓。
  老的数据目录 ✓ 第一次启动时 ✓ 整个搬过去 ✓（订阅 ✓、设置 ✓、日志 ✓ 都在里面 ✓）✓，
  搬不动时 ✓ 日志里说清 ✓。顺手去掉一个误提交的 Python 字节码缓存 ✓（里面写着旧的项目路径 ✓）。
- 程序启动的内核只用本地套接字说话 ✓：读节点 ✓、测速 ✓、换成员 ✓、重载配置 ✓、
  日志和连接那些流 ✓，全都走套接字 ✓，不走 HTTP ✓。
  运行时配置里不再写 `external-controller` ✓ → 内核 ✓ 不开网络端口 ✓；
  「外部控制器地址」这个选项 ✓ 从设置页去掉 ✓（老安装里那个键 ✓ 读的时候清掉 ✓，
  日志里说一句 ✓）。
- 没匹配上的节点 ✓ 只写进应用日志 ✓：页面上不再有「有 N 个订阅节点未在内核中找到」✓
  那条横幅 ✓，也没有「代理合集不在内核中」✓ 的提示条 ✓。
- 订阅卡片上「即将过期」的提醒挪到订阅名字后面了 ✓：提醒就挨着名字 ✓，一眼就能看见 ✓。
- mihomo 配置页面的每个选项都有中文名字和说明：标签是中文名，说明里写着这个选项在配置文件里的键名和
  它做什么；只在某个平台上内核才认的选项（Linux、Android、macOS 的那些）单独分组，不和通用的选项
  混在一起。
- mihomo 配置页面的数字选项不再用加减号：只保留一个输入框，输入非数字的字符不会写进配置。
- mihomo 配置页面去掉了内核已经移除的 `global-client-fingerprint`（填了内核每次启动都报错），补上了
  macOS 专用的 `recvmsgx` 和 `sendmsgx`；覆盖文件里还留着这个键的，读取时一并丢掉。

- 节点页改成表格了 ✓：名字 ✓、延迟 ✓、协议 ✓、订阅 ✓、能力 ✓ 五列 ✓；
  点表头就排序 ✓（名字和延迟两列 ✓，再点一次换方向 ✓），表上面那个框打几个字就筛 ✓；
  右键点一行 ✓ 有个菜单 ✓，里面能「测试延迟」✓（就测那一行那个节点 ✓）；
  表格只画看得见的行 ✓，节点多的时候也不卡 ✓。
- 出口分组可以用正则挑节点了 ✓：条件里多一个「正则匹配」✓，正则写得不对时 ✓
  保存前就拦下来 ✓（说得清是哪一条 ✓）。
- 预置了 33 个常用的出口分组 ✓（地区 ✓、线路类型 ✓、倍率 ✓、用途 ✓）：
  新的安装 ✓ 第一次启动就有 ✓；已有的安装 ✓ 在出口分组页点「导入预置分组」✓ 就补上 ✓。
  它们就是普通的分组 ✓：能改名 ✓、能改条件 ✓、能禁用 ✓、能删除 ✓。
- 规则编辑器的「匹配内容」下面挂着机器上已有的规则集名字 ✓（新版本 0.11.0 的
  输入框候选列表 ✓）：打几个字就能看到 ✓，选中 ✓ 名字就填进去了 ✓。
- GPUI Kit 升到 0.11.0 ✓：表格 ✓、标签页 ✓、菜单 ✓、滚动条 ✓、弹窗 ✓ 和输入框 ✓
  都修了一批毛病 ✓。
- 顺手去掉一个没用的依赖 ✓：内置的代码编辑器没有了 ✓，`tree-sitter` ✓ 一族（还带 C
  编译 ✓）不再进依赖树 ✓，少编一次 C ✓。
- 策略管理的导出文件 ✓ 更全了 ✓：
  geo 那部分 ✓ 现在有 geo 文件要用的每一项 ✓（dat 还是 mmdb ✓、加载模式 ✓、
    自动更新 ✓、更新间隔 ✓、四个 geo 文件的下载地址 ✓）；
  规则集 ✓ 自己一节 ✓（`rule-providers` ✓，按名字 ✓），规则按名字指着它 ✓，
    一个规则集的设置 ✓ 只写一遍 ✓；旧文件 ✓（设置写在规则里 ✓）✓ 照样读 ✓。
- 关于页能查程序自己的新版本了 ✓：按一下「检查更新」✓ 就问 GitHub ✓ 有没有新版本 ✓，
  有的话 ✓ 说一声 ✓，再点一下 ✓ 就打开发布页 ✓；没网 ✓ 不报错 ✓，只说没查到 ✓。
  查哪个仓库 ✓ 由程序配置说了算 ✓（`update-repository` ✓）。
- 有 CI 了 ✓：推 main 和提 PR 都会跑格式 ✓、编译 ✓、测试 ✓、clippy ✓ 四道检查 ✓。
- 页面层也有测试了 ✓：程序在没屏幕的窗口里画出来 ✓，点击也模拟 ✓，
  所以测试说的就是用户看到的样子 ✓ 和用户能做到的事 ✓。
- 写运行时配置不再卡界面了 ✓：读数据库、写文件、让内核重新读一遍，
  全都在后台线程里做 ✓，写完了界面自己刷新 ✓。
- 顺手修了两个真 bug ✓：
  mihomo 配置页上的开关和数字项改了以后 ✓ 以前只写 settings.yaml ✓，
    runtime.yaml 没跟着变 ✓，内核拿到的还是老值 ✓，现在跟着变了 ✓；
  内核接口的请求在设了密钥的时候 ✓ 少了空行 ✓，请求是坏的 ✓，
    「重新加载运行时配置」和自动重载都收不到回应 ✓，现在好了 ✓。
- 两个用不到的遗留页面删掉了（项目管理、任务中心 ✓），地图也跟着改了 ✓。
- README 里那句「把配置交给运行中的内核还没做」✗ 改掉了 ✓（内核管理页的「重新加载运行时配置」就是它 ✓）。
- 规则集的两个坑说清楚了（规则集是规则的一部分 ✓）：路径要放在内核的数据目录里（写相对路径 ✓，留空就由内核自己放 ✓，
  填了别的 ✓ 保存前就拦下来 ✓）；两个规则用同一个规则集名字 ✓ → 编辑器里就说重名 ✓
  （内核只存一份 ✓）。
- 程序配置里的开关不再是摆设了：「订阅更新后重启内核」✓ 打开之后订阅更新完内核自己重启 ✓；
  「静默启动」✓ 打开之后程序启动时不开窗口 ✓，菜单栏图标是唯一的入口 ✓；
  「开机自启动」✓ 还没做（要往系统登录项里写东西，得管理员权限）✓，所以先置灰 ✓ 并说明为什么 ✓。
- 策略管理里多了一份内置的「默认策略」：已经在用的机器也能一键拿到那套分组和规则了（之前只有新的安装有）；
  它能应用、不能删，也能导出成文件。
- 策略组里能手动挑「默认节点」、DIRECT 和 REJECT 了（以前这三张卡片点了没反应）；内核现在指着谁，
  那张卡片就亮边框。
- 展开的策略组卡片不再把下面的内容顶出页面：成员有自己的一份高度，多出来的在卡片里滚。
- mihomo 配置页面的说明文字不再超出边界：说明改到控件下面（按控件的宽度换行），页面改成单列（这一页自己左边还有一列目录，两列放不下），单行的输入框也不再拉满整行。
- mihomo 配置页面的默认设置回到程序自己那份（DNS 还是 Redir Host、NTP 关着、路由标记 0、没有嗅探，
  也没有规则集）；默认的策略分组和路由规则还是给的那套 ✓。
- 新的安装默认带上了给的那套策略分组和路由规则：`proxy-groups` 里只取分组配置（名字、类型、测速地址、
  间隔、懒惰模式、图标），里面的成员由程序自己生成（每个分组都先装上「默认节点」）。已经装好的程序不受
  影响，它自己的分组和规则一个字都不动。
- 图标集里加了 Qure 彩色图标包（310 个图标，在自己的分组里；两个包里有同一个图标时两个都留着）。
- 图标集之前不出来，是因为程序用的是上次「更新图标集」存下来的那份（里面没有新加的图标包）；现在存下来
  的那份和程序自带的那份合起来用，新加的图标包就出来了。
- 策略组里那个「已删除的出口分组」不是真删了：那是内置的「默认节点」（每个策略都装它），程序以前
  认不出它才那么显示（数据本身是好的 ✓）。现在它有自己的卡片（默认节点 · 内置分组），编辑框里也是
  它的名字，不是 id。
- 路由规则多了一种类型「规则集」（RULE-SET）：规则集不再混在 mihomo 配置里，改成在规则里填它的设置
  （类型、行为、格式、下载地址、更新间隔、路径），程序自己把它写进运行时配置的 `rule-providers`。
- 关于目标 IP 的规则（IP 网段、IP 后缀、IP 所属 ASN、国家代码、规则集）多了「附加参数」：不解析域名
  （`no-resolve`）和匹配来源 IP（`src`）。

- 表格里的字能选中复制了：连接、日志、出口检测、解锁检测这四张表，都可以用鼠标划一段字，
  按 ⌘C 就复制走了（表格的样子没变：日志的级别还是彩色的，日志的内容还是等宽的）。
- 表格比窗口宽的时候，下面有一条横向的滚动条：连接页的表格有八列，窗口窄的时候最后一列
  「流量」以前会被挡住，现在拖得动了。表格装得下的时候（比如日志页）不会多出一条没用的滚动条。

- 内核管理页多了一组「内核服务」：说清楚服务装没装、在不在跑，有「安装服务」和「卸载服务」两个
  按钮（装的时候 macOS 问一次管理员密码，卸的时候再问一次）。
- 程序里所有的提示条都能手动关掉了（右上角一个叉）：页面上的错、对话框里的错、节点页那几条提
  醒都算。关掉的只是提示，日志里的话都还在。

- 内核开着 TUN 的时候不再报 `operation not permitted` 了：建 TUN 网卡要管理员权限，所以这种
  情况下内核改由系统服务来起——程序会装一个 launchd 的守护进程（装的时候 macOS 问一次管理员
  密码，**系统就记住了**，以后重启内核不用再输）。守护进程只听「起/停/重启」三种命令，服务本身
  跑在 root 身份上，所以 TUN 能建起来。不用 TUN 的时候一切照旧，内核还是以用户的身份跑。
- 修好了「连不上内核服务」：服务被杀之后会留下一个套接字文件 ✓，程序以前只看文件在不在 ✓，
  就以为服务还在 ✓，于是不装服务 ✓，连过去被拒绝 ✓。现在程序要真的连上才算服务在 ✓，服务不在
  就重新装 ✓（已经装过的也会先卸下来再装 ✓）。
- 内核被强杀之后 TUN 设备会留在那里 ✓，下一个内核就用不了它 ✓（`resource busy` ✓）。程序现在会
  看看设备名有没有被占 ✓，占了就换一个空着的 ✓（日志里会说一声 ✓）。

- 拖拽的时候能看清楚会插到哪里了：两个卡片之间有一条线，指着哪条线就插在那里；两张卡片中间
  的空隙也算一个位置（插在那条缝里）。策略分组、出口分组、路由规则都一样。
- 策略分组和出口分组里，正在用的那张成员卡片边框是亮的（内核说这个组现在指着谁，就高亮谁）。
- 内置的「漏网之鱼」和「默认节点」也能像自定义分组那样编辑了：「漏网之鱼」右键有「编辑分组」，
  可以挑它要用的出口分组和「默认节点」；「默认节点」的「编辑策略」能改它的成员，而且不会把它
  自己装进自己（那会让内核转圈）。「漏网之鱼」的成员存下来了，下次打开还在。

- 拖拽排序能把卡片放到任何位置了（策略分组、出口分组、路由规则）：以前落点总是按第一张能拖的
  卡片算，所以往上拖不动、只跟下面那张换；现在指针在哪张卡片上，就放在它前面还是后面，内置的
  「默认节点」照样在最前。
- 策略分组和出口分组里能手动选成员了：展开以后点一个成员卡片（一个节点或一个出口分组），这个
  组就走它——内核那边的 `select` 组听用户的。只有「手动选择」的组能这样挑（自动选择、自动回退
  和负载均衡是内核自己挑的）。

- 内置的「漏网之鱼」改成兜住出口分组和「默认节点」，不再摊开全部节点：没命中规则的流量从出口
  分组出去，而不是从节点里随便挑一个。现在三层是套着的——策略分组装着「默认节点」和出口分
  组，「默认节点」装着出口分组，「漏网之鱼」装着「默认节点」、出口分组、DIRECT 和 REJECT。
- 分流策略页最后一张卡片（「漏网之鱼」）说的是它兜住什么，展开看得见它的成员：「默认节点」、每
  个出口分组、DIRECT 和 REJECT。
- 策略视图里「默认节点」画在出口那一列了（它是别的策略组的成员），不再算成「指向的出口已经不存
  在」。

- 策略分组里指着已经不存在的出口分组（或已经不在的节点）的成员，会被自动排除：程序读策略组时就
  收拾掉并写回数据库，所以内核能启动，那个出口分组也删得掉了。删掉一个出口分组时，所有指着它的
  策略分组也不再指着它。
- 运行时配置的提醒不再挡住内核启动：提醒（成员已经不在了之类）只是写进日志，配置写不出来才是
  错。
- 订阅停用以后，策略分组里指着它节点的成员也自动清掉（订阅删除、订阅更新、程序启动时也一样）：
  订阅关掉以后内核就拿不到它的节点了，那个成员也就没有意义。订阅重新开回来以后成员不自己回来，
  重新挑一下就行；订阅只是流量用完或者到期了的话，成员还留着。

- 分流策略页多了一个内置的「默认节点」策略组，永远在最前：它默认装着所有的出口分组（可以改成
  别的），其他的每个策略分组都带着它，而且它在成员里排第一——出口分组不用再一个一个挑了。
- 拖拽排序能往上排了（策略分组、出口分组、路由规则）：以前落点是按被拖的卡片自己的位置算的，所以只
  能往下挪一格；现在按指针走了多远算，想放哪儿就放哪儿。
- 出口分组和策略分组的编辑器能滚动了，手动选节点（出口分组的「手动指定节点」、策略分组的「添加成
  员 → 节点」）都够得着。

- GPUI Kit 升到 0.10.0：可搜索的下拉框把输入匹配的字高亮（选节点、选分类、选网卡）；忙着
  的按钮转圈（内核的启动/停止/重启、测试页的检测按钮、出口分组的测速）；表格的滚动条一直看得见
  （测试页和日志页），一眼知道右边和下面还有东西。

- 测试页：一项检测算不算完，看耗时那一格有没有数：站点（或服务）回答了就显示它的耗时，这项检测
  也就算完了；正在问的那一项转圈，其它列空着。以前要等整轮检测结束，耗时才一起出来。
- 测试页：能改并发数了——按钮旁边有一个下拉，写着现在的并发数（排队 / 2 / 4 / 8），排队就是一个
  一个来；两个标签（出口检测、解锁检测）用同一个数，记在程序配置里。
- 测试页：表格里每一列的内容都居中（表格中间，小结卡片还是老样子）；「耗时」这一列改成线路的
  往返时间：连上代理、开隧道、和站点做完 TLS 握手要多久（和 clash-verge 的延迟同一个口径，也能
  和节点页的延迟对着看）；站点自己回答的快慢不在里面；测不到时那一格是空的。
- 测试页：重新检测时，上一次的答案先清掉——只有名称和分类留着，地址、地区、CDN 节点、耗时和
  结果都空着（答案不是真的了），正在测的那一项的耗时那一格转圈，转圈的图标也上下居中了。
- 日志页：级别按钮（全部 / 错误 / 警告 / 信息 / 调试）挪到筛选框前面，文字也用那个级别的颜色
  （错误是红的，警告是黄的，调试是灰的），所以一眼就看得见按钮在筛什么。
- 分流策略页：拖动策略组时跟着指针的整张卡片在暗黑模式里看得见了（它在自己的窗口里画，那
  里的字没有颜色，所以颜色说清楚了）；内置的「漏网之鱼」也能展开，展开以后看得见它兜住的节
  点；出口分组的卡片和策略组一样了：拖动时整张卡片跟着指针，放下以后滑到新的位置。
- 内核管理页：「查看运行时配置」改成「编辑运行时配置」，用系统的编辑器打开 runtime.yaml；旁边
  多一个「重新加载运行时配置」——读回用户改过的文件，让内核重新读它（走本地套接字，不走网
  络），并把改动同步回 mihomo 配置（程序自己写的节点、代理组和规则不搬回去，用户的设置搬回
  去，所以下一次生成运行时配置时改动还在）。
- 出口分组可以手动指定节点了：编辑器里能搜索节点并多选；挑了节点以后，这个组在运行时是
  select，成员就是挑的节点（条件只在没有手挑节点的时候用）。
- 拖动策略组排序：整张卡片跟着指针走；放下以后卡片滑到新的位置，不是跳过去。
- 测试页：重新测试的时候，正在测的那一项延迟那一格也转圈（它还留着上次的答案，所以要单独标出
  来）；按关键字筛选的输入框挪到检测按钮那一行；小结卡片还是原来的样子（数字不居中），只有表格
  里的内容居中；出口检测结果卡片里的 IP 地址带上地方和旗帜。
- 日志页：去掉表格上面的「程序日志」几个字，筛选框和级别按钮跟刷新按钮同一行；两个标签都一
  样。
- 分流策略页：内置的「兜底」分组改成策略组里的一张卡片，改名叫「漏网之鱼」，用 yu(1) 的图标，
  也不再说「永远排在最后」。
- 系统代理：设置里写明 PAC 文件在哪儿，按钮直接用系统的编辑器打开它。
- 测试页清爽了：跟结果有关的字都居中（小结里的数字和地址、表格里的判定和耗时），说明性的
  文字都去掉（表格的标题、「分流规则在起作用」这类句子、「还没有检测过」的提示）。
- 解锁检测的总超时也是 5 秒：一个服务可能要问好几次（它自己的回答、它的边缘节点、备用地
  址），现在这些加起来最多 5 秒，单次请求用剩下的时间。
- 程序配置页里加了「系统代理」这一组：可以把系统的代理指向内核（地址和端口），用 PAC 模式
  （页面上能看见 PAC 文件的内容），有代理守卫（别的程序改了系统的代理设置时改回来，也能设
  守卫多久看一次），还有默认绕过哪些地址。macOS 上改系统的代理设置要管理员密码，程序会像
  别的程序那样问一次。
- 测试页的延迟有颜色了：150 毫秒以下（成功、可用）是绿色，500 毫秒以下是黄色，5000 毫秒以
  下（不可用）是红色，连不上这类没测出结果的是灰色；两个测试的默认超时时间也从 8 秒改成 5 秒。
  正在测的那一项，延迟那一格显示一个转圈的图标。
- 添加订阅的对话框开着的时候，从菜单栏面板点 IP 信息跳到首页，添加完订阅会回到订阅页（以
  前留在首页，添加的订阅看不见了）；对话框也不会再自己冒出来。
- 订阅页不再有横幅：订阅出的问题（上次更新失败、上次操作失败、添加时的提醒）用红色的图标
  标在它自己的卡片上，鼠标移上去用 hover card 说出详情；不属于任何订阅的问题（订阅数据库
  不可用、运行配置写不出来）标在页面标题旁边。添加订阅时表单填错，话在对话框里说。更新
  订阅一开始就把卡片上的旧标记清掉，别让卡片在更新的时候还说着上次的事。
- 日志页清爽了：轮转规则、程序日志的文件路径、已轮转的文件清单都不显示了（轮转规则在「程序
  配置」里看），内核日志上面那句「通过内核的 WebSocket 接口读取」的说明也去掉了；「打开日志
  目录」按钮挪到页面右上角。表格因此高了一大截，最小窗口下也有两百多像素了。
- 出口检测的表格：没检测的时候「分类」那一列不再是空的（分类是清单里就有的 ✓）；以前
  「colo」那一列改名叫「CDN 节点」——它是回答请求的那个 CDN 节点（机房），和「出口地区」
  不是一回事。
- 测试页表格里的目标名和服务名写成普通文字了（以前是个按钮，看着像按钮）：写着「Cloudflare」
  「ChatGPT」那样的字，点它还是只检测那一个。
- 窗口不够高的时候，用了数据表格的页面（连接、日志、测试）里，表格的底部不再被状态栏挡
  住，最后几行数据滚得到：工作区的高度改成算出来的（窗口减去菜单栏和状态栏），页面因此
  有了确定的高度，表格占满页面上剩下的地方，底边始终在状态栏上面。连接页的表格以前只有
  表头那么高（页面外面那一层不是 flex 盒子），现在填满页面。窗口也有最小尺寸了
  （720×640），拖不下去，所以表格永远有地方；日志页的日志文件路径写成一行，路径再长也
  不会占掉表格的地方。
- 测试页的第二个标签「解锁检测」：问 154 个流媒体和 AI 服务（Netflix、Disney+、ChatGPT、
  Claude、TikTok、BBC iPlayer……）在你这个地址上开不开，它们看到的是哪个国家。检测办法照
  unlock-check（服务自己的地区接口、它的 Cloudflare 边缘、重定向的次数、能不能打开），请求
  经过内核的代理端口，所以测到的是分流规则的结果。结果用数据表格展示（服务 / 分类 / 判定 /
  地区 / 依据 / 耗时，判定分可用、不可用、未知、连不上），可以单个检测、勾选批量检测或全
  部检测，答案一个一个回来，不用等全部跑完。
- 测试页改成多标签页，先做了第一个标签「出口检测」：问四十来个站点（Cloudflare 的
  `/cdn-cgi/trace`）看到的是哪个出口地址，结果用数据表格展示（能排序、能按关键字筛）。
  表格上面的小结写着成功几个、失败几个、看到几个不同的出口地址；看到不止一个就说分流规
  则在起作用。请求经过内核的代理端口，所以测到的是分流规则的结果；内核没有代理端口时直
  连，页面上会说明。
- 出口检测还能看地方：表格里多了「出口地区」和「colo」两列，国家的旗帜写在旁边（Cloud
  flare 的 colo 是回答请求的那个机房，`HKG` 就是香港）。旗帜是画出来的图片，不是 emoji：
  emoji 的旗在有的系统上画不出来（macOS 没有台湾的旗，画出来是空框），所以加了依赖
  `rs-grid-icons` 拿 254 面国旗的 SVG 来画。
- 出口检测可以自己挑要检测的站点：没检测过的时候表格里就是所有的站点，点站点的名字就检
  测那一个，勾上几个再点「检测选中」就检测那几个，「检测全部」是全查。几个一起检测的时候，
  谁的答案先回来谁先显示，不用等全部跑完。
- 表格的分类筛选换成了可以多选的下拉框：勾哪几个分类，表格就只显示哪几个分类。
- 内核默认开一个本机的混合代理端口（7890，mihomo 自己的默认也是这个），出口检测用它；端
  口可以在「Mihomo 配置」里改。
- Mihomo 配置页里选出口网卡不用手写了：`interface-name` 改成下拉菜单，没选的时候写着
  「自动选择」，旁边有按钮可以重新读一遍网卡。`tun.include-interface` 和
  `tun.exclude-interface` 也一样（这两项可以多选：点一下加进去，再点一下拿掉，选中的打
  勾）。
- 网卡的下拉清爽了：只放内核能用的网卡（有 IP 地址、不是回环的那些），每一项写着它的
  IP 地址，下拉顶上可以搜索（按网卡名或按地址）。现在选中的网卡总在下拉里，所以看得见
  自己选的是什么。
- 首页「IP 综合报告」下面的三段（参考维度、风险检测、场景适配）每一项改成上下排列：项目
  名在上、分数在下（居中），几项横着排，横着放不下就换到下一行，分数排成列；小标
  题用更亮的颜色并且加粗。
- 订阅卡片上标出报错了：上次更新失败的订阅，卡片上有一个红色的警示圈图标，悬停在上面
  能看到报错的原文（以前只有页面顶上的一条横幅，看不出是哪个订阅出的问题）。顺带把
  「已用完」的标记改成禁止号，免得和报错的图标一样。
- 点菜单栏面板里的 IP 信息卡片（任何地方都行），主窗口会打开在首页，首页里的
  「IP 综合报告」卡片亮一下（边框和光晕是主题的品牌色），过一会儿自己恢复。
- 程序日志改用标准的 logger（`log` crate）写：日志的格式只有一处写，页面解析不再靠
  猜；行的末尾多了毫秒，同一秒里的几行也能分出先后。
- 内核日志页的时间列带上日期了，排序是真的按时间排（跨天也对）：内核写日志文件时写
  的是完整时间，从内核实时来的行补上今天的日期。
- 订阅卡片用图标代替一部分文字：本地、已用完、已过期各有图标，节点数、更新时间、
  到期时间前面也各有图标。
- 节点页的测速结果不再弹 hover card（点它测速照旧）。
- 打包成各平台应用的脚本齐了：macOS（应用包）、Windows（可执行文件加 zip）、Linux
  （可执行文件、菜单入口、图标加 tar.gz，另有一个安装脚本）。脚本开头先查环境，缺
  什么就说什么、怎么装，再停下。
- 提交都用 agent 身份了（`agent <agent@localhost>`，仓库本地的 git 配置里写好了），
  克隆下来按 CONTRIBUTING 里的说明设一下就行。
- 菜单栏面板里：等级的字母（B）放在分数的左边，旗子和地方那一行的右边是 cleanip 的
  品牌（图标加名字，点它打开站点的网址）；「IP 综合报告」「流量」「内存」这些字样
  没有了。
- 菜单栏面板里的流量用图画出来了（上传和下载两条线），下面写着这一刻的速率。
- 首页的 IP 综合报告也照着面板的样子画：地址大，等级和分数在右边，下面是旗子和地
  方；解析出来的内容一段都没有少（参考维度、风险检测、场景适配都还在）。
- 菜单栏面板里的报告照着 cleanip.io 的报告重画了：地址用大字，分数放在一个圆环里
  （圆环填到分数那么满，分数写在圆中间），下面一行是旗子和地方，右边是等级。
- 菜单栏面板的边不再有两条线：卡片不画自己的边，只留窗口影子的那条线（以前影子
  和卡片的边挨在一起，看着是重影）。
- 菜单栏面板的中线对着菜单栏图标的中线：以前是面板的右边对着图标的右边，面板偏在
  一边。面板摆在显示器边上时会被挪回来，不会挂到屏幕外面。
- 点面板外面的地方，面板自己收起来了（点别的程序、点主窗口、点桌面都算）。
- 点菜单栏图标，面板不会开一下就没了：图标上的点击以前算两次（按下一次、松开一次），
  面板开了又被收掉。
- 节点页的节点卡片换位置时有过渡效果了：位置变了（改了排序、换了订阅标签、窗口
  的大小变了、上面的卡片变高了）卡片会从原来的地方滑到新的地方。移动得太远（超过
  半个屏幕）就不滑，而是淡出再淡入——不然整张列表换顺序的时候，页面会空一大阵。
- 卡片的标识从「第几张」改成用节点的名字：换顺序的时候，悬停的高亮跟着卡片走，
  不会跑到别的卡片上。
- 点菜单栏图标弹出一个小面板：一行 IP 综合报告（地址 · 位置 · 评分）、一行流量
  （上传/下载速率）、一行内存（内核占用）。面板在图标下面，主窗口关着的时候
  也能用；右键菜单里也有「显示面板」。
- 程序配置里多了一项「菜单栏面板」，IP 综合报告、流量、内存每一项都能单独开关，
  记在程序配置里（`panel-items`）。
- 出口地址报告的状态改成全局的：主窗口和菜单栏面板看的是同一份报告。

- 订阅页顶部那条「添加栏」收起来了：标题栏右边多了一个「+」图标按钮，点它弹出
  「添加订阅」对话框，对话框里有「远程订阅」（链接和 User-Agent）和「本地订阅」
  两页；本地订阅的「选择文件」按钮弹出系统自己的文件选择框（GPUI 的
  `App::prompt_for_paths`），选中的文件直接加进来；选择框打不开时对话框里会写出
  原因。
- 节点页原来那一行「测速」收进对话框了：标题栏有个「测速设置」按钮，里面是测速
  链接和超时（毫秒），保存后写进程序配置。
- 节点页的「测试延迟」按钮改成主按钮样式；点某个节点的延迟时，这个按钮**不会**变成
  加载状态（只有整组的测试才会）。「重启内核」按钮在重启的过程中变成转圈的加载
  状态。
- 连接页的筛选框下面留了一段空隙，筛选框和表格不再挤在一起。

- 订阅更新失败的日志也带上订阅的名字（`更新订阅失败（白月光）：…`）：一轮定期更新
  更新好几个订阅，每个订阅一行，没有名字就不知道是哪一行。
- 生成运行时配置时，除了停用的订阅，**流量已用完**和**已过期**的订阅也不带节点
  进去。节点页用同一条规则列节点，所以不会出现「内核里没有这些节点」的假警告；
  订阅卡片上标着「已用完」「已过期」，说明节点为什么少了。
- 程序日志记「订阅已更新」的时候，把订阅的名字也记上（`订阅已更新：白月光`）：一轮
  定期更新会更新好几个订阅，日志里每个订阅一行，没有名字就不知道是哪一行。
- 去掉「代理」和「规则配置」两个空页面：它们只有一句「尚未实现」，规则的内容由
  「分流策略」页管着。
- 节点页提示「有 N 个订阅节点未在内核中找到」时，「重启内核」的按钮放进提示框
  里面，不再挂在提示框外面；「内核未启动」的提示也是一样的画法。
- 节点页点节点的测速结果，重新测的就是这个节点（问内核要这个节点的延迟，不是
  整个订阅的）；测试中的时候延迟那里是一个转圈的小图标，不是「测试中…」的字样。
- 订阅页：链接和 User-Agent 两个输入框上面加了 label；多了一个「添加本地订阅」，
  填一个本地 yaml 文件的路径就能把它加进来（卡片上标着「本地」）。本地订阅也是
  一条 `file://` 开头的链接，所以添加、更新、定期更新走的是同一套代码，每一轮
  定期更新都会重新读一遍那个文件。
- 节点页提示「有 N 个订阅节点未在内核中找到」时，提示旁边多了一个「重启内核」
  按钮：内核重启前会用订阅重新生成一次运行时配置，所以缺的节点就补进去了；
  内核起来之后节点列表自动重新读一遍，页面自己就更新了，不用切页面。
- 节点列表的排序记在程序配置里（`node-sort`），换程序之后还是换过的那一种排序。
  配置里的词不认识就用默认排序，程序照常起来。
- 连接页和日志页的表格支持调列宽、排序、换列顺序和筛选：列宽可以拖表头右边的
  把手调整，双击把手把列宽贴合内容，调整好的宽度不会被每秒刷新的数据弹回去；
  每一列都能点表头的箭头排序（降序、升序、回到默认顺序）；表头可以拖着换顺序，
  换完之后表头和每一行的内容仍然对得上。连接页可以按关键字筛（来源、目标、
  域名、协议、链路、规则），日志页可以按关键字筛，也能按级别筛（错误、警告、
  信息、调试）。列宽、列顺序和筛选条件跟着窗口活着，不写到磁盘。
- 定期更新订阅改成整体更新：以前每个订阅各自记着上次更新的时间、各自算自己
  到没到间隔，所以同一轮更新里的订阅其实散在不同的时间里。现在整轮只有一个
  时钟——间隔到了，把所有参与了定期更新的订阅一起下载，收齐之后统一刷新列表、
  统一重生成一次运行时配置。手动更新其中一个订阅不再把整轮推后。这一轮的时间
  记在订阅数据库里，所以重启程序不会立刻又跑一轮。
- Lay the overview page out as a grid: the IP report, the traffic and the
  memory are three cards of a GPUI Kit `GridLayout`, so they can be dragged and
  resized. The 「Agent 工作流」and 「模块导航」cards are gone.
- Draw the traffic of the core as a line plot with two lines on one pair of
  axes, the upload rate and the download rate, with a legend that names them.
- Read the traffic and the memory of the core in the background all the time
  instead of when the overview page is opened, so the samples are already there
  when the page opens and the curve is not cut off when the page is left and
  opened again. The reader reads the address of the controller again on every
  attempt, so it finds the core again after it has been restarted.
- Say the unit of the traffic and the memory charts: the traffic is a rate per
  second, so the numbers carry `/s`, and the time axis of both charts labels
  only a few moments, so the labels of two minutes of samples do not run into
  each other.
- Show the connections of the core on the 连接 page: the core pushes its
  active connections over the WebSocket interface `/connections`, every second,
  and the page lists them in a table with the newest connection first. The
  columns are the establishment time, the source, the destination, the domain,
  the protocol, the chain of proxies, the rule that was hit and the traffic of
  the connection. The table scrolls virtually, so a core with hundreds of
  connections costs the same as one with ten.
- Show the logs in a table: the 程序日志 and the 内核日志 tabs both list their
  lines with the columns 时间 / 级别 / 来源 / 内容, and the level of a line is
  coloured, so an error is seen at once.
- Show the traffic and the memory of the core on the overview page: the core
  sends a sample of both every second, over the WebSocket interfaces
  `/traffic` and `/memory`, and they are drawn as two charts — the upload and
  the download rate, and the memory the core takes.
- Show the icons that were missing: the program registered only the default
  icon bundle of GPUI Kit, so every icon outside it — the crossed out refresh
  of a subscription that keeps out of the automatic update, and the icons of
  首页 / 订阅 / 分流策略 / 调试 in the sidebar — was never drawn. The bundle is
  a super set of the icons the program names, so the extra ones are embedded
  by hand now, and a test reads the icon names out of the source and checks
  that every one of them can be loaded.
- Split the log page into two tabs: 程序日志 shows the log file of the program
  and the files that were rotated away, 内核日志 shows the live log of the core.
  Each tab is refreshed on its own.
- Read the log of the core over its WebSocket interface (`GET /logs`) instead
  of its log file, so the lines arrive while they happen; the collection can be
  paused and resumed, and the connection is made again when the core drops it.
- Fill the log of the core with the lines that came before the connection, so
  a restarted core does not leave the page empty: the core does not send its
  log to a new subscriber, so the lines are taken from its log file.
- Show the logs the other way round, with the newest line on top.
- Use `clash.mate` as the User-Agent of a new subscription; it can be changed
  in the add bar and in the edit dialog, and every subscription keeps its own.
- Let a subscription keep out of the automatic update on its own: the edit
  dialog has an 自动更新 switch, a subscription that has turned it off shows a
  crossed out refresh icon after its name on its card, and it is left alone
  even while the program-wide 定期更新订阅 switch is on. The icon is drawn in
  the secondary text colour of the theme, which is the only one of them that
  every colour scheme keeps readable.
- Update the subscriptions that are due on their own, following the program-wide
  定期更新订阅 switch and the update interval; the worker was configured but
  never run before.
- Keep the application running in the menu bar (macOS) and the system tray
  (Windows) when the main window is closed: the window can be opened again from
  the icon, and only the "退出" item of its menu really quits the application.
- On macOS, take the Dock icon out together with the main window and bring it
  back when the window opens again, so the application behaves like a menu bar
  tool while no window is open.
- Redraw the node cards in the layout of Clash Verge: the name and the latency
  on the first line, the protocol and the UDP/XUDP tags on the second; an exit
  group shows the node it currently points at together with its type.
- Let the exit groups inside a policy group share one grid with the nodes, and
  give DIRECT and REJECT the same card, leaving out the information they do not
  have.
- Initialize the Git repository with ignore rules for build output and runtime
  data, normalized text files, and identifiable agent commits that follow
  `<type>(<scope>): <subject>` and update this changelog.
- Record the plan for the repository setup and the commit conventions in
  `docs/plans/git-repo-and-commit-conventions.md`.
