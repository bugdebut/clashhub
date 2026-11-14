# Mihomo 配置页：网卡改成下拉选择

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `src/features/network_interfaces/mod.rs` | 读本机的网卡，记下每张网卡有没有地址、是不是回环 | `libc`（unix）、`gpui_kit` 的全局状态 |
| `src/features/mihomo_config/mod.rs` | 认字段的种类（`Interface` / `InterfaceList` ✓）、说明文字、存值 | `serde_yaml` |
| `src/pages/settings/global_settings.rs` | 画下拉菜单、刷新按钮，把选中的网卡写回去 | 上面两个模块 |

读网卡是系统的事 ✓，所以不放在页面里 ✓。页面只管画 ✓，不碰系统调用 ✓。

## 2. 状态归属

| 状态 | 放在哪 | 为什么 |
| --- | --- | --- |
| 本机的网卡列表 | `features::network_interfaces::NetworkInterfaces`（全局 ✓） | 三个字段（`interface-name` ✓、`tun.include-interface` ✓、`tun.exclude-interface` ✓）共用一份 ✓；刷新一次三张菜单都是新的 ✓ |
| 每个字段选了什么 | `features::mihomo_config::MihomoSettings`（全局 ✓） | 本来就在那儿 ✓，写进 `settings.yaml` ✓、写进 `runtime.yaml` ✓ |

页面不另存一份 ✓。

## 3. 读网卡

unix 上用 libc 的 `getifaddrs` ✓：

```text
系统给出的一行        读出来的网卡
en0 (没有地址)   ─┐
en0 192.168.1.5 ─┴─→  en0：有 IPv4、没有 IPv6
```

- 系统是**一个地址给一行** ✓，所以同一个网卡的名字会出现好几次 ✓。这里把同一个名字
  的几行并成一张网卡 ✓（`has_ipv4` / `has_ipv6` 用或并起来 ✓）。
- 排序：有 IPv4 的在前面 ✓，其余按名字 ✓（有名字的先排是按 ASCII ✓，`XHC0` 在 `en0`
  前面 ✓；这跟 `ls` 一样 ✓，不用另定规矩 ✓）。

读不到网卡（Windows ✓）时 `list()` 返回空的 ✓，`SUPPORTED` 为假 ✓，页面退回文本框 ✓。

## 4. 页面上的画法

```text
interface-name        [ 自动选择 ▾ ]  [ ↻ ]
出口网卡；选「自动选择」由内核按系统路由自动挑。写成本机没有 IP 地址的网卡会让内核连不上任何节点，节点测速会返回 503
```

- 下拉的第一项是「自动选择」✓（内核自己挑 ✓）；后面是每一张网卡 ✓。
- 网卡的名字后面标出能不能用 ✓（`interface_hint` ✓）：

| 网卡 | 标出来的字 |
| --- | --- |
| `en1`（有 IPv4 ✓） | 不标 ✓ |
| `awdl0`（只有 IPv6 ✓） | 「（只有 IPv6 地址）」✓ |
| `en7`（什么都没有 ✓） | 「（没有 IP 地址）」✓ |
| `lo0`（回环 ✓） | 「（回环网卡）」✓ |

- 旁边的刷新按钮（`↻` ✓）重新读一遍网卡 ✓（`NetworkInterfaces::refresh` ✓），提示
  「重新读取网卡」✓。
- 按钮上显示选中的网卡名 ✓；一个都没选就是「自动选择」✓。

### 单值和多选

| 字段 | 种类 | 选一项时 | 「自动选择」 |
| --- | --- | --- | --- |
| `interface-name` | `Interface` ✓ | 选中这一张 ✓ | 清空 ✓ |
| `tun.include-interface` | `InterfaceList` ✓ | 加进去；已经在了就拿掉 ✓ | 清空整个列表 ✓ |

多选时勾选过的项打勾 ✓（`PopupMenuItem::checked` ✓），单值时只有当前这张打勾 ✓。

### 存值

- 单值：`MihomoSettings::set_text` ✓ → `settings.yaml` 里是 `interface-name: en1` ✓。
- 多选：`MihomoSettings::set_list` ✓ → `settings.yaml` 里是一个列表 ✓。

## 5. 错误与空状态

- **一张网卡都读不到** ✓：下拉里只有「自动选择」✓；读不到网卡的系统（Windows ✓）根本
  不画下拉 ✓，退回文本框 ✓。
- **存的值不是本机的网卡**（用户手写的、或者网卡没了 ✓）：下拉里没有这一项打勾 ✓，按
  钮上显示的是写着的名字 ✓（用户看得见自己写了什么 ✓）。
- **写不进 `settings.yaml`** ✓：页面上已有的错误提示会显示 ✓（`MihomoSettings` 自己的
  机制 ✓）。

## 6. 测试策略

- 单元测试 ✓：
  - 每一张网卡都有名字 ✓；没有重复的名字 ✓；有 IPv4 的排在前面 ✓；回环认得出来 ✓。
  - 三个字段的种类对得上 ✓（`mihomo_config` ✓）。
- 手动 ✓：真的程序里点一遍 ✓（选网卡 ✓、多选 ✓、取消 ✓、刷新 ✓、写进文件 ✓）。

## 7. 回退

把 `ConfigFieldKind` 的两种新种类去掉 ✓，`interface_field` 去掉 ✓，页面回到文本框 ✓。
