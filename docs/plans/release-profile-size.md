# release 编译配置：把可执行文件压小

## 规划

**目标**

用 `[profile.release]` 把 Windows 的 exe 和 macOS 的 app 压小，行为不变。

**配置**

```toml
[profile.release]
opt-level = "s"
lto = "fat"
codegen-units = 1
strip = "symbols"
```

**不做的事**

- 不用 `panic = "abort"`：它会改变行为（任何 panic 直接结束进程），另议。
- 不改依赖和特性：体积的大头是框架（gpui-pre / gpui-base / gpui-component 及其 `image`、SVG、ICU 依赖），项目这边关不掉。

**验收标准**

1. `cargo build --release` 成功。
2. 四道门禁通过。
3. 实测：同一份源码，默认配置与新配置的 exe 大小都记下来。

**风险**

- 构建时间变长（`lto` + 单 codegen unit）；GitHub Actions 的 60 分钟超时要观察。
- `opt-level = "s"` 偏体积，界面渲染可能略慢。

## 设计

只在 `Cargo.toml` 加 `[profile.release]` 一段，不动代码。

## 结果（2026-12-06，Windows x86_64，rustc 1.100.1）

| 配置 | exe 大小 | 构建时间 |
|---|---|---|
| 默认 release | 49,856,512 字节 | 8 分 49 秒 |
| 本配置 | 32,102,912 字节 | 25 分 53 秒 |

减少 17,753,600 字节（35.6%）；构建时间约为原来的三倍，GitHub Actions 的 60 分钟超时仍然够。

- `cargo build --release` 退出码 0。
- 四道门禁：见提交时的记录（fmt / check / test / clippy）。
- 未验证：界面在 `opt-level = "s"` 下是否变慢（要跑真的程序）；macOS 的 `.app` 体积没有实测，
  同一套配置应当有相近的比例。
