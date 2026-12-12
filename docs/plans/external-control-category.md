# 外部控制分类

## 目标

「Mihomo 配置」页（`page.mihomo`）增加一个顶级分类「外部控制」，管理内核的外部控制相关选项：

| 选项 | 平台 | 说明 |
| --- | --- | --- |
| `external-controller` | 全部 | 控制器网络地址，可编辑，写进运行时配置 |
| `external-controller-cors.allow-origins` | 全部 | CORS 来源白名单 |
| `external-controller-cors.allow-private-network` | 全部 | CORS 是否允许访问局域网 |
| `external-controller-unix` | *nix（Linux、macOS、Android） | 程序自管，只读 |
| `external-controller-pipe` | Windows | 程序自管，只读 |
| `external-controller-tls` | 全部 | 控制器 HTTPS |
| `external-controller-routing-mark` | Linux | 控制器的路由标记 |
| `external-doh-server` | 全部 | 控制器端口上的 DoH |
| `secret` | 全部 | API 密钥 |
| `external-ui` | 全部 | 外部界面目录 |
| `external-ui-name` | 全部 | 外部界面名字 |
| `external-ui-url` | 全部 | 外部界面下载地址 |

## 依据

- 用户要求：新增顶级分类「外部控制」，并给出各选项的平台标注。
- 用户决定（问卷 `ask_00440aaba5c6f731c0c0b01d4`）：
  - 只让 `external-controller` 生效 ✓：可编辑 ✓，真正写进运行时配置 ✓，
    内核按填写的地址开 TCP 端口 ✓；
  - `external-controller-unix` ✓ 与 `external-controller-pipe` ✓ 仍由程序接管 ✓，
    页面只读展示 ✓，并标注「程序自管」✓。
- 该决定与 `docs/decisions/0036-local-socket-only.md` 的第 2、4 条相悖 ✓，
  新 ADR（0044）取代那两条 ✓，程序与内核之间的通信 ✓ 仍然只走本地套接字 ✓。
- 平台标注沿用 `docs/decisions/0033-platform-specific-mihomo-options.md` 的分组做法 ✓：
  只在本平台生效的选项 ✓ 单独成组 ✓（「仅 Linux」「仅 Windows」…）✓。

## 验收标准

1. 「Mihomo 配置」页的左侧分类里多出「外部控制」✓，点开能看到上表里的选项 ✓。
2. `external-controller` 可编辑 ✓，改完写进 `settings.yaml` 与 `runtime.yaml` ✓，
   内核因此在填写的地址上开 TCP 端口 ✓。
3. `external-controller-unix` ✓ 与 `external-controller-pipe` ✓ 只读 ✓，
   控件里是程序真正用的套接字/管道路径 ✓，说明里写着「程序自管」✓。
4. 只在本平台生效的选项 ✓ 单独成组 ✓；别的平台的选项 ✓ 不显示 ✓
   （沿用 `docs/plans/hide-other-platform-settings.md` 的做法 ✓）。
5. 隐藏的选项 ✓ 仍写进 `settings.yaml` 与 `runtime.yaml` ✓（设置可能跨设备共用 ✓）。
6. 门禁全绿：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、
   `cargo clippy --all-targets --all-features -- -D warnings` ✓。

## 范围

改动：

- `src/features/mihomo_config/fields.rs`：平台模型（加 Windows ✓、范围支持多个平台 ✓）、
  元数据（新选项的名字与说明 ✓、平台范围 ✓）。
- `src/features/mihomo_config/mod.rs`：`ConfigCategory` 加「外部控制」✓、
  分组按新分类归拢 ✓、只读项的取值 ✓、`OWNED_OPTIONS` 去掉 `external-controller` ✓。
- `src/config/default.yaml`：加 `external-controller` 键 ✓。
- `src/features/runtime_config/mod.rs`：不再从运行时配置里删掉 `external-controller` ✓；
  程序写的管道键也当作程序自己写的 ✓。
- `src/features/core_manager/mod.rs`：管道路径在所有平台都能取到 ✓，
  本地套接字/管道的路径有一个统一的入口 ✓。
- `src/features/mihomo_controller/mod.rs`：地址填错 ✓ 不再让程序失去对内核的控制 ✓。
- `src/pages/settings/global_settings.rs`：只读控件的渲染 ✓。
- `src/pages/render_tests.rs`：断言跟着改 ✓。
- 文档：`docs/plans/` ✓、`docs/designs/` ✓、`docs/decisions/0044-` ✓、
  `docs/ui-map.md` ✓、`CHANGELOG.md` ✓。

不改：

- 内核与程序之间的通信方式 ✓：仍然只走本地套接字 ✓（ADR 0036 第 1、3 条不动 ✓）。
- 全局分类的分组方式 ✓（不在本次范围内 ✓）。
- 其它平台选项的隐藏规则 ✓。

## 步骤

1. 测试先行（先失败）：分类里有这些选项 ✓；`external-controller` 进运行时配置 ✓；
   程序自管项是只读的 ✓；平台范围正确 ✓。
2. 改元数据与平台模型 ✓。
3. 加分类与分组 ✓。
4. 改默认配置、运行时配置与控制器解析 ✓。
5. 改页面的只读控件 ✓。
6. 门禁：fmt、check、test、clippy ✓。
7. 文档：ADR ✓、ui-map ✓、CHANGELOG ✓。

## 风险

- **平台模型变了**：`Platform` 加 Windows ✓ → `Platform::current()` 在 Windows 上
  不再是 `None` ✓ → 依赖「None 表示 Windows」的地方要改 ✓
  （`docs/designs/hide-other-platform-settings.md` 记的就是这个 ✓）。
- **地址填错会让程序失去内核**：`external-controller` 成了用户能改的选项 ✓，
  填坏了不能让程序连不上内核 ✓ → 控制器解析要兜住 ✓（见设计 ✓）。
- **默认值为空**：默认 `external-controller: ""` ✓ → 空值会被裁掉 ✓ →
  内核不开这个端口 ✓ → 与现在的行为一样 ✓。
- **旧的安装**：以前 `external-controller` 会被读配置时清掉 ✓，
  现在它是用户的选项了 ✓ → 读到的老配置里的这个键会被当真 ✓。
