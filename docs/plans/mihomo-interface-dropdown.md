# Mihomo 配置页：网卡改成下拉选择

## 规划

**目标**

Mihomo 配置页里的 `interface-name` 不再手写名字，改成从本机网卡列表里下拉选「自动选
择」或某一张网卡，并且可以重新读取网卡列表。`tun.include-interface` 和
`tun.exclude-interface` 同样处理（这两项是列表，可以多选）。

**验收标准**

1. `interface-name` 是一张下拉菜单：第一项是「自动选择」，后面是本机的每一张网卡。
2. `tun.include-interface` / `tun.exclude-interface` 也是下拉菜单，但可以多选：点一下
   加进去，再点一下拿掉；「自动选择」把整个列表清空。
3. 下拉菜单旁边有一个刷新按钮，点一下重新读一遍本机的网卡（用户插了网线、VPN 起来了）。
4. 网卡的名字后面标出这张网卡能不能用：没有 IP 地址的、只有 IPv6 地址的、回环的，都说
   清楚。
5. 选中的值写进 `settings.yaml`（`interface-name` 是字符串，两个 tun 的是列表），页面
   上显示选中的网卡名。
6. 读网卡列表的代码放在自己的模块里，页面只管画。

**涉及范围**

- 新模块 `src/features/network_interfaces/`：读本机的网卡。
- `src/features/mihomo_config/mod.rs`：多两种字段种类（`Interface` / `InterfaceList`）。
- `src/pages/settings/global_settings.rs`：画下拉菜单和刷新按钮。
- `src/main.rs`：启动时读一次网卡。
- 页面 ID：`page.mihomo`（没有动导航）。

## 设计

### 网卡列表放在自己的模块里

读网卡是系统的事，不是页面的事 ✓，所以放在 `src/features/network_interfaces/` ✓：

- `NetworkInterface` 一张网卡：名字、有没有 IPv4、有没有 IPv6、是不是回环 ✓。
- `NetworkInterfaces` 全局状态：现在这张列表 ✓。
- `list()` 读网卡 ✓（unix 用 libc 的 `getifaddrs` ✓）。
- `init(cx)` 启动时读一次 ✓，`NetworkInterfaces::refresh(cx)` 重新读 ✓。

三个字段共用这一份列表 ✓：刷新一次，三张下拉菜单都是新的 ✓。

### 列表里每一项能看出能不能用

内核从没有 IP 地址的网卡出去是不行的 ✓（默认配置里就写着这一点 ✓），所以名字后面标
出来 ✓：

- 回环（`lo0`）→「（回环网卡）」✓
- 有 IPv4 → 什么都不标 ✓
- 只有 IPv6 →「（只有 IPv6 地址）」✓
- 什么都没有 →「（没有 IP 地址）」✓

有 IPv4 的排在前面 ✓：能用的网卡不用滚就能找到 ✓。

### 字段的种类

`ConfigFieldKind` 多两种 ✓：

- `Interface`：选一张网卡（`interface-name` ✓）。
- `InterfaceList`：选几张网卡（`tun.include-interface` / `tun.exclude-interface` ✓）。

`field_kind` 按路径认这两项 ✓；页面上这两种画成下拉菜单 ✓。读不到网卡的系统（Windows
✓）退回原来的文本框 ✓。

### 选中的网卡怎么存

- `interface-name`：`MihomoSettings::set_text` ✓（一个字符串 ✓）。
- 两个 tun 的：`MihomoSettings::set_list` ✓（换行隔开的列表 ✓），点一下加进去、再点
  一下拿掉 ✓。

## 编码

1. `src/features/network_interfaces/mod.rs`：新模块 ✓（读网卡 ✓、排序 ✓、5 个单测 ✓）。
2. `src/features/mod.rs`：注册模块 ✓。
3. `src/main.rs`：启动时 `features::network_interfaces::init(cx)` ✓。
4. `src/features/mihomo_config/mod.rs`：两种新的字段种类 ✓、按路径认 ✓、说明文字 ✓。
5. `src/pages/settings/global_settings.rs`：`interface_field` ✓（下拉 ✓、多选 ✓、刷新 ✓）、
   `interface_hint` ✓（网卡能不能用 ✓）。

## 测试

- 单元测试：读网卡的模块 5 个 ✓（每一项都有名字 ✓、没有重复 ✓、有地址的排在前面 ✓、
  回环认得出来 ✓、机器总有网卡 ✓）；`mihomo_config` 1 个 ✓（三个字段的种类对 ✓）。
- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 手动：真的程序里点一遍（选网卡 ✓、多选 ✓、刷新 ✓、写进 `settings.yaml` ✓）。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/ui-map.md`：Mihomo 配置页（网卡下拉 ✓）
- `docs/designs/mihomo-interface-dropdown.md`：本次的设计
- 本文件

## 风险

- **Windows 读不到网卡** ✓：`SUPPORTED` ✓ 为假 ✓，页面退回文本框 ✓，用户还是能手写
  网卡名 ✓。
- **网卡很多** ✓：下拉菜单可以滚 ✓；有 IPv4 的排在前面 ✓。
- **内核不认这个字段的写法** ✓：存的是网卡的系统名字（如 `en1` ✓），和手写的一样的
  ✓。
