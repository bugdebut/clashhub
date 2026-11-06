# 设计：geodata 预下载

对应计划：`docs/plans/geodata-predownload.md`。

## 1. 模块边界

```
app.rs::start_core                        启动流程：先确保 geodata，再 validate/spawn
    │
    ├── features/core_manager/geodata.rs  geodata 清单、缺失检查、下载、原子写入（无 UI）
    │       └── features/core_manager/download.rs::download_asset  复用已验证的下载与进度逻辑
    │
    └── features/core_manager/process.rs  -t 校验与启动（已有）

pages/settings/core.rs                    Starting 状态显示下载进度（读取 App 的只读快照）
```

依赖方向：`app → core_manager::geodata → core_manager::download`。`geodata.rs` 不依赖 `app` 或 GPUI。

## 2. geodata 清单

```rust
pub const GEODATA_FILES: [GeodataFile; 3] = [
    GeodataFile { name: "geoip.dat",    url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geoip.dat" },
    GeodataFile { name: "geosite.dat",  url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geosite.dat" },
    GeodataFile { name: "country.mmdb", url: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/country.mmdb" },
];
```

- URL 与 `default.yaml` 中 `geox-url` 的 geoip/geosite/mmdb 一致。
- 文件放在数据目录根（与 `-d` 目录一致）。
- 不下载 `asn`（已验证启动不需要）。

## 3. 缺失检查

- 文件不存在，或大小为 0，视为缺失。
- 不做内容校验（上游无签名）。损坏文件导致的 `-t` 失败会在输出中体现，并给出"删除 geodata 后重试"的提示。

## 4. 下载与原子写入

对每个缺失文件：

1. 请求 URL，检查 HTTP 状态码。非 2xx 直接失败，不写文件。
2. 写入 `<name>.tmp`（与目标同目录）。
3. 写入完成后 `flush`，再重命名为 `<name>`。
4. 任一步失败：删除 `.tmp`，保留已有的旧文件（若存在），返回错误。

下载逻辑复用 `download::download_asset` 的分块读取与速度计算，但它不检查状态码，所以 geodata 模块在调用前先发一次 `HEAD` 或在 `download_asset` 之前检查 `send()` 结果。为避免改动内核下载的既有行为，geodata 模块自己发请求并检查状态码，只复用其分块读取逻辑的思路，不直接调用 `download_asset`。

### 进度

- 共享 `Arc<RwLock<GeodataProgress>>`，字段：当前文件名、已下载字节、总字节、速率、已完成文件数、总文件数。
- 与内核下载一致：后台线程写入，UI 只读快照。

## 5. 启动流程（修改 `App::start_core`）

```
Stopped/Failed/Exited
  → Starting(geodata 阶段)           显示"正在下载 geodata（x/3 文件）"
  → regenerate runtime.yaml
  → start_managed（-t 校验与 spawn）
  → Running / Failed
```

- geodata 阶段放在后台线程，与现有启动线程合并为一个任务，避免两个任务竞争 `_core_process_task`。
- 进度通过通道之外的共享只读快照传给 UI：UI 线程每 200 毫秒读取一次快照（复用 `start_core_watch` 的定时模式），或在 `Starting` 期间由现有的任务循环刷新。本设计选择后者，减少新任务。
- geodata 全部已存在时跳过下载，直接进入原有流程，状态不经过下载阶段。

## 6. 状态与错误

- `CoreRunState::Starting` 增加可选的 geodata 进度：`Starting { geodata: Option<GeodataProgressSnapshot> }`。
- 下载失败：`Failed("geodata 下载失败：<文件名>：<原因>")`，并说明数据目录与可重试。
- 下载失败不尝试启动内核（避免用不完整数据启动）。
- 失败信息中不包含完整 URL 之外的敏感信息（URL 本身是公开地址，可以展示）。

## 7. 页面

- `Starting` 状态：显示"正在准备 geodata（x/3）"，并显示当前文件的进度条与速率，风格与内核下载进度一致（复用 `download_progress` 的样式）。
- `Failed`：显示失败原因与"重试"按钮（即再次"启动"）。

## 8. 测试策略

- `geodata.rs` 纯逻辑：
  - 缺失判断（不存在、空文件、已有完整文件）。
  - 临时文件命名与原子替换（用本地临时目录与模拟内容，不依赖网络）。
  - 下载失败时删除临时文件、保留旧文件。
- 下载的 HTTP 状态检查：用本地 `TcpListener` 模拟 404 与 200 响应，验证非 2xx 不写入目标文件。这避免依赖外网。
- 端到端：在本机真实运行应用，点击启动，确认 geodata 下载、`-t` 通过、内核进入运行状态（人工验证，记录结果）。

## 9. 兼容性与回退

- 不改变 `runtime.yaml` 与 `settings.yaml`。
- 已存在的 geodata 不会被覆盖，除非文件损坏（大小为 0）。
- 回退：删除 `geodata.rs` 与 `start_core` 中的准备步骤，恢复原行为。

## 10. 实现说明（与设计的差异）

- **进度展示**：`GeodataProgress` 已在下载过程中更新（文件序号、总文件数、已下载字节、总字节、速率），`app.rs` 的启动循环每 100 毫秒把快照写入 `CoreRunState::Starting { geodata }`。页面目前只显示文字"正在下载 geodata（x/y）：文件名"，尚未显示字节数、速率与进度条。这是设计第 7 节的未完成项。
- **快照过滤**：只有 `total_files > 0` 的快照会进入 `Starting`。这修正了重启时出现"正在下载 geodata（0/0）"的问题：`download_missing` 在无需下载时直接返回，但循环在它运行期间会读到默认快照。
- **下载复用**：设计选择 geodata 模块独立实现分块读取，而不直接调用 `download::download_asset`，因为后者不检查 HTTP 状态码，会把错误页面写成 geodata。代价是约 30 行重复逻辑。
- **安装状态**：`install_status` 在空闲时显示"已安装 {当前版本}"，由用户选择确定。
