# ADR 0003: mihomo 核心下载依赖选择

- 状态：已采纳
- 日期：2026-10-27

## 背景

实现 mihomo 核心自动初始化时，需要从 GitHub Release 下载二进制、解析 JSON、解压 `.gz`/`.zip`。项目此前仅依赖 `gpui-kit`，没有网络或压缩库。

## 决策

1. 使用 `reqwest`（启用 `blocking`、`json`、`rustls-tls`）作为 HTTP 客户端。
2. 使用 `serde` + `serde_json` 解析 GitHub Release API 响应。
3. 使用 `flate2` 解压 macOS/Linux 的 `.gz` 包。
4. 使用 `zip` 解压 Windows 的 `.zip` 包。

## 候选方案与未选择原因

- **ureq / attohttpc**：同步客户端体积更小，但对重定向、HTTPS、大文件流式下载的支持不如 reqwest 成熟；GitHub Release 下载链路较长，可靠性优先。
- **tokio + reqwest async**：可以更好地处理进度流，但会引入完整的 tokio 运行时。GPUI Kit 已有自己的前后台执行器，额外 tokio 运行时会增加复杂度和二进制体积。
- **reqwest::blocking + 独立线程**：在 GPUI 前台任务中通过 `std::thread::spawn` 运行 reqwest blocking 下载，既避免阻塞主循环，又不必管理 tokio runtime，是本项目当前阶段的最小可行方案。

## 后果

- 编译时间和二进制体积会有所增加，但获得成熟的 HTTP/HTTPS/重定向支持。
- 下载逻辑运行在独立线程中，与 GPUI 执行器解耦，状态同步通过共享进度结构 + 前台轮询完成。
- 后续若需要并发下载、取消、更精细的进度控制，可再评估是否引入 tokio 或 async runtime 适配层。

## 验证

- `cargo check` 通过。
- `cargo test` 中平台检测与 Release 解析测试通过。
- 手动运行应用，删除 `core/mihomo` 后确认能自动下载并跳转 Dashboard。
