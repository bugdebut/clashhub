# Mihomo 配置页：网卡改成下拉选择

## 规划

**目标**

Mihomo 配置页里的 `interface-name` 不再手写名字，改成从本机网卡列表里下拉选「自动选
择」或某一张网卡，并且可以重新读取网卡列表。`tun.include-interface` 和
`tun.exclude-interface` 同样处理（这两项是列表，可以多选）。

下拉里只放内核能用的网卡（**有 IPv4 地址、不是回环** ✓），每一项旁边写着它的 IP 地
址 ✓，下拉可以**搜索**（按网卡名或按地址 ✓）。

**验收标准**

1. `interface-name` 是一张下拉菜单：没选的时候写着「自动选择」，选了就写着网卡的系统名
   （如 `en1` ✓）。
2. `tun.include-interface` / `tun.exclude-interface` 也是下拉菜单，但可以多选：点一下加进
   去，再点一下拿掉；选中的打勾 ✓。
3. 下拉菜单顶上有一个搜索框：按网卡名搜，按 IP 地址也搜 ✓。
4. 下拉里只有内核能用的网卡：没有 IPv4 地址的和回环的不出现 ✓；每一项写着它的 IP 地
   址 ✓。
5. 现在选中的网卡总在下拉里（哪怕它已经不能用了 ✓），用户看得见自己选的是什么 ✓。
6. 下拉旁边有一个刷新按钮，点一下重新读一遍本机的网卡（用户插了网线、VPN 起来了 ✓）。
7. 选中的值写进 `settings.yaml`（`interface-name` 是字符串，两个 tun 的是列表 ✓）。

**涉及范围**

- `src/features/network_interfaces/`：读本机的网卡（名字、地址、是不是回环 ✓）。
- `src/pages/settings/interface_picker.rs`：下拉菜单本身（新的模块 ✓）。
- `src/features/mihomo_config/mod.rs`：两种字段种类（`Interface` / `InterfaceList` ✓）。
- `src/pages/settings/global_settings.rs`：把这两个字段画成下拉 ✓。
- 页面 ID：`page.mihomo`（没有动导航 ✓）。

## 设计

### 网卡列表放在自己的模块里

读网卡是系统的事，不是页面的事 ✓，所以放在 `src/features/network_interfaces/` ✓：

- `NetworkInterface` 一张网卡：名字 ✓、IPv4 地址 ✓、IPv6 地址 ✓、是不是回环 ✓。
- `NetworkInterfaces` 全局状态：现在这张列表 ✓。
- `list()` 读网卡 ✓（unix 用 libc 的 `getifaddrs` ✓，地址用 `std::net` 变成文字 ✓）。
- `init(cx)` 启动时读一次 ✓，`NetworkInterfaces::refresh(cx)` 重新读 ✓。

三个字段共用这一份列表 ✓：刷新一次，三张下拉菜单都是新的 ✓。

### 只放内核能用的网卡

内核是从网卡出去的 ✓，没有 IPv4 地址的网卡出去不了 ✓（默认配置里就写着这一点 ✓：写
成本机没有 IP 地址的网卡，节点测速会返回 503 ✓），回环更是出不去 ✓。

所以下拉里只有**有 IPv4 地址、不是回环**的网卡 ✓。本机上三十来张网卡，一下就剩四张 ✓
（`en1` ✓、`en9` ✓、`utun0` ✓、`utun1999` ✓）。

**但现在选中的网卡总在下拉里** ✓：它可能刚刚没有地址了 ✓，或者它的地址掉了 ✓，用户
看得见自己选的是什么 ✓，也才改得掉 ✓。它排在能用的网卡后面 ✓。

### 地址写在下拉里

每一项的名字旁边写着它的地址 ✓（有 IPv4 就写 IPv4 ✓，只有 IPv6 就写 IPv6 ✓，都没有就
写「没有 IP 地址」✓，回环写「回环网卡」✓）。

### 下拉可以搜索

用组件库的**可搜索下拉**（`Combobox` ✓）：顶上有一个搜索框 ✓，输入的字按网卡名和地
址找 ✓（`matches` ✓）。网卡多的机器上不用滚 ✓。

## 编码

1. `src/features/network_interfaces/mod.rs`：网卡带上地址 ✓（`ipv4` ✓、`ipv6` ✓、
   `is_loopback` ✓）、`can_be_used()` ✓、地址变成文字 ✓。
2. `src/pages/settings/interface_picker.rs`：新模块 ✓（下拉 ✓、搜索 ✓、多选 ✓、刷新 ✓）。
3. `src/features/mihomo_config/mod.rs`：两种新的字段种类 ✓、按路径认 ✓。
4. `src/pages/settings/global_settings.rs`：这两个字段画成下拉 ✓。

## 测试

- 单元测试：读网卡的模块 6 个 ✓（每一项都有名字 ✓、没有重复 ✓、能用的排前面 ✓、回环
  认得出来 ✓、回环不能用 ✓、机器总有网卡 ✓）；`mihomo_config` 1 个 ✓（三个字段的种类
  对 ✓）。
- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 手动：真的程序里点一遍 ✓（搜索 ✓、选 ✓、多选 ✓、清空 ✓、写进 `settings.yaml` ✓）。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目 ✓
- `docs/ui-map.md`：Mihomo 配置页（网卡下拉 ✓）
- `docs/architecture.md`：新模块的位置 ✓
- `docs/designs/mihomo-interface-dropdown.md`：本次的设计 ✓
- 本文件 ✓

## 风险

- **Windows 读不到网卡** ✓：`SUPPORTED` ✓ 为假 ✓，页面退回文本框 ✓。
- **地址变了** ✓：刷新按钮重新读一遍 ✓（地址和网卡都会变 ✓）。
- **下拉里的网卡和配置里的对不上** ✓：配置里的名字总在下拉里 ✓，对不上时写着「没有这
  张网卡」✓。
- **内核不认这个字段的写法** ✓：存的是网卡的系统名字（如 `en1` ✓），和手写的一样的 ✓。
