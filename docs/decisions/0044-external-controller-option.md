# 0044：外部控制器地址交给用户，本地套接字仍归程序

## 背景

ADR 0036 说「程序只用本地套接字和内核说话」✓，其中第 2、4 条 ✓：

- 运行时配置不写 `external-controller` ✓ → 内核不开网络端口 ✓；
- 「外部控制器地址」这个选项从设置页去掉 ✓。

去掉之后 ✓，用户想给自己的内核开一个 RESTful 接口 ✓（路由器上的 mihomo ✓、
局域网里的面板 ✓）✓，只能在程序外面改 ✓，改不了 ✓。

mihomo 自己的选项 ✓ 里有一整组是管外部控制的 ✓：`external-controller` ✓、
`external-controller-cors` ✓、`external-controller-tls` ✓、
`external-controller-routing-mark` ✓、`external-doh-server` ✓、`secret` ✓、
`external-ui` ✓ 系列 ✓，还有 `external-controller-unix` ✓ 与
`external-controller-pipe` ✓（本地套接字 ✓）。

## 决策

1. `page.mihomo` 增加顶级分类「外部控制」✓，收纳上面这一组选项 ✓。
2. **只有 `external-controller` 交给用户** ✓：可编辑 ✓，
   写进 `settings.yaml` 与 `runtime.yaml` ✓，
   内核 ✓ 按填写的地址开 TCP 端口 ✓。
   默认值是空 ✓ → 空值被裁掉 ✓ → 内核不开端口 ✓ → 默认行为不变 ✓。
3. `external-controller-unix` ✓ 与 `external-controller-pipe` ✓ **仍由程序接管** ✓：
   运行时配置里的这两个键 ✓ 由程序写入 ✓（程序与内核之间的通信 ✓ 走它们 ✓），
   页面 ✓ 只读展示 ✓，并标注「程序自管」✓。
4. **程序与内核之间的通信仍然只走本地套接字** ✓（ADR 0036 第 1、3 条不动 ✓）：
   客户端 ✓ 优先用本地端点 ✓；用户填的 `external-controller` ✓ 是给别的
   客户端用的 ✓，不是给程序用的 ✓。
5. 地址填错 ✓ 不能让程序失去对内核的控制 ✓：控制器解析遇到解不开的地址 ✓
   改用默认地址 ✓ 并在日志里说一句 ✓。

这条取代 ADR 0036 的第 2、4 条 ✓；ADR 0036 的第 1、3 条 ✓ 与「不偷偷换成 HTTP」✓
继续有效 ✓。

## 候选方案与后果

- **全部交给用户**（不采用）：`external-controller-unix` ✓ 与 `-pipe` ✓
  一旦能被改 ✓，用户填的路径 ✓ 就可能和程序用的不一样 ✓，
  程序会连不上自己的内核 ✓。
- **什么都不给**（不采用）：用户要在程序外面改 ✓，改不了 ✓。
- **只给 `external-controller`**（采用）：程序要的本地端点 ✓ 不受影响 ✓，
  用户要的 TCP 端口 ✓ 自己开 ✓；代价是 ✓ 用户填的地址 ✓ 只对别的客户端有用 ✓，
  程序自己的流量 ✓ 一点不走它 ✓。

## 风险与约束

- **默认值为空** ✓：内核不开网络端口 ✓，和以前一样 ✓。
- **平台范围** ✓：`external-controller-unix` ✓ 是 *nix ✓，
  `external-controller-pipe` ✓ 是 Windows ✓，
  `external-controller-routing-mark` ✓ 是 Linux ✓；
  别的平台的选项 ✓ 不在本机显示 ✓（沿用 ADR 0033 ✓）。
- **只在本平台生效** ✓：`external-controller` ✓ 本身 ✓ 各个平台都生效 ✓。
- **地址填错** ✓：程序走本地套接字 ✓，不受影响 ✓；日志里会说一句 ✓。

## 验证

- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`：均退出码 0 ✓。
- 单元测试 ✓：十一个选项都在「外部控制」里 ✓；`external-controller` 进运行时配置 ✓；
  程序的套接字 ✓ 不被当成用户改的值 ✓；地址填错 ✓ 仍然拿得到控制器 ✓；
  平台范围 ✓ 正确 ✓。

## 关联

- `docs/plans/external-control-category.md`
- `docs/designs/external-control-category.md`
- `docs/decisions/0036-local-socket-only.md`（第 2、4 条被本文取代 ✓）
- `docs/decisions/0033-platform-specific-mihomo-options.md`
- `docs/ui-map.md`
