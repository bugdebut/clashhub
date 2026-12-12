# 设计：外部控制分类

## 分类

`ConfigCategory` 加一个变体 `External` ✓，标题「外部控制」✓，排在最后 ✓
（`ALL` = 全局 ✓、DNS ✓、TUN ✓、NTP ✓、外部控制 ✓）。
`from_path` 按路径的第一段分派 ✓，这十一个键都归到它 ✓：

```
external-controller  external-controller-cors  external-controller-unix
external-controller-pipe  external-controller-tls
external-controller-routing-mark  external-doh-server
secret  external-ui  external-ui-name  external-ui-url
```

`external-controller-cors` 是嵌套的映射 ✓ → 它的两个子键跟着它 ✓
（第一段是 `external-controller-cors` ✓）。

## 平台模型

`Platform` 加 `Windows` ✓。`PlatformScope::Only` 从「一个平台」改成「一组平台」
（`Only(&'static [Platform])` ✓），因为：

- `external-controller-unix` 是 *nix ✓ → Linux ✓、macOS ✓、Android ✓；
- `external-controller-pipe` 是 Windows ✓；
- `external-controller-routing-mark` 是 Linux ✓（原本就是 ✓）。

已有的三十二处 `Only(Platform::X)` ✓ 改成 `Only(X)` ✓，语义不变 ✓。
几个平台集合写成常量 ✓（`LINUX` ✓、`MACOS` ✓、`ANDROID` ✓、`WINDOWS` ✓、
`UNIX` ✓），元数据表和分组都用它们 ✓。

`Platform::current()` 在 Windows 上返回 `Some(Windows)` ✓：管道选项要在 Windows 上显示 ✓。
`None` 从此表示「说不清是哪个平台」✓，不再是 Windows ✓。

## 分组

- 根上的标量选项 ✓ 按分类收进「基础设置」✓；
  「外部控制」这一类的根标量 ✓ 走平台分组 ✓（`external-controller-routing-mark` ✓、
  `external-controller-unix` ✓、`external-controller-pipe` ✓ 各自成组 ✓），
  其余分类的根标量 ✓ 维持现在的样子 ✓（不在本次范围内 ✓）。
- 组标题：平台集合直接列出来 ✓（「仅 Linux」✓、「仅 Linux、macOS、Android」✓、
  「仅 Windows」✓），与 ADR 0033 的做法一致 ✓。
- 只在本平台生效的选项 ✓ 仍然不显示 ✓（沿用隐藏规则 ✓），
  但值照旧写进 `settings.yaml` 与 `runtime.yaml` ✓。

## 外部控制器地址

`external-controller` 变成用户能改的选项 ✓，链路上有三处：

1. `src/config/default.yaml` 加 `external-controller: ""` ✓；
   空值会被 `prune_empty` 裁掉 ✓ → 内核不开这个端口 ✓ → 和现在一样 ✓。
2. `OWNED_OPTIONS` 里去掉它 ✓：读配置时不再清掉 ✓，
   `take_custom` 也不再把它从用户改过的运行时配置里剔除 ✓。
3. `src/features/runtime_config/mod.rs` 不再把 `external-controller` 从运行时配置里删掉 ✓。

程序自己和内核说话 ✓ 仍然只走本地套接字 ✓（ADR 0036 第 1 条不动 ✓）：
运行时配置里 `external-controller-unix` ✓（或 `-pipe` ✓）照旧由程序写入 ✓，
客户端 ✓ 优先走本地端点 ✓（`mihomo_controller` 里 `local` 优先 ✓）。

**填错怎么办**：`external-controller` 现在是用户能改的 ✓，
填坏了不能让程序连不上内核 ✓ → `controller_from_str` 遇到解不开的地址 ✓
不再报错 ✓，改用默认地址 ✓ 并在日志里说一句 ✓。
程序走的是本地套接字 ✓，所以这个兜底 ✓ 不影响它自己的通信 ✓。

## 程序自管的两项

`external-controller-unix` ✓ 与 `external-controller-pipe` ✓ 是程序写进运行时配置的 ✓
（`local_controller()` ✓），用户改不了 ✓：

- 页面上的控件 ✓ 是只读的 ✓（`Input::readonly` ✓），
  里面是程序真正用的路径 ✓（`core_manager::local_controller_path()` ✓）；
- 说明里写着「程序自管」✓。

新增 `ConfigFieldKind::Readonly` ✓ 来表示这种控件 ✓。
管道路径 ✓ 在所有平台都能取到 ✓（`controller_pipe_path` ✓ 不再只在 Windows 上编译 ✓），
本地路径 ✓ 有一个统一入口 ✓。

## 页面

只读控件 ✓ 跟普通输入框一样排 ✓（同样的宽度 ✓、同样的说明位置 ✓），
只是不能改 ✓。搜索 ✓ 照样能搜到 ✓（关键词里有路径和名字 ✓）。

## 测试

- 分类：十一个选项都在「外部控制」里 ✓；
- 平台：`external-controller-unix` ✓ 在 Linux/macOS/Android 上显示 ✓、
  在 Windows 上不显示 ✓；`external-controller-pipe` ✓ 只在 Windows 上显示 ✓；
- 生效：`external-controller` 写进 `runtime.yaml` ✓；
- 只读：程序的套接字路径 ✓ 不被当成用户改的值收回去 ✓；
- 渲染：页面上有「外部控制器地址」✓。
