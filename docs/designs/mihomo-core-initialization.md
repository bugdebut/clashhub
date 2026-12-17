# 设计：mihomo 核心初始化下载

> 路径更新：核心不再存放于仓库 `core/`，统一存放于平台应用数据目录的 `core/` 子目录。详见 `app-data-and-menu.md`。

## 组件边界

```text
src/app.rs
│ 持有 App 状态：current_page、initialization_state、download_task
│ 启动时检查 core/mihomo 并触发下载任务
│
├─ src/ui/workspace.rs / shell.rs   （无需改动，仅按 Page 分发）
│
├─ src/pages/mod.rs                 （新增 page.initialization 枚举与调度）
│  └─ src/pages/initialization.rs   （仅负责渲染初始化页面）
│
└─ src/features/core_manager/       （纯业务逻辑，不依赖 UI）
     ├─ mod.rs                      （状态类型、公共接口）
     ├─ platform.rs                 （OS/ARCH/CPU 等级映射）
     └─ download.rs                 （GitHub API、下载、解压、安装）
```

## 状态所有权

### `App` 新增字段

```rust
pub struct App {
    pub current_page: Page,
    pub initialization: InitializationState,
    _download_task: Option<Task<()>>,
}
```

- `current_page`：仍由 `App` 拥有。若需要初始化则初始化为 `Page::Initialization`，完成后切回 `Page::Dashboard`。
- `initialization`：记录初始化/下载进度、版本、错误。`page.initialization` 只读渲染此状态。
- `_download_task`：持有后台+前台任务，防止被 Drop 取消。

### `InitializationState`（位于 `features/core_manager`）

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub enum InitializationState {
    #[default]
    NotNeeded,
    Checking,
    Downloading { progress: DownloadProgress, version: String },
    Failed(String),
}
```

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

impl DownloadProgress {
    pub fn percent(&self) -> f32 { ... }
}
```

## 页面导航与数据流

1. **启动检测**（`App::default` 或 `main` 初始化后）：
   - 调用 `core_manager::is_mihomo_installed()`。
   - 若已存在：`current_page = Page::Dashboard`，`initialization = Complete`。
   - 若缺失：`current_page = Page::Initialization`，`initialization = Downloading { progress: 0/None, version: "" }`，并启动下载任务。

2. **下载任务**（`App` 方法）：
   - 使用 `cx.spawn(|this, mut cx| async move { ... })` 启动前台任务。
   - 前台任务内部使用 `std::thread::spawn` 启动真正的同步下载线程，避免阻塞 GPUI 主循环。
   - 下载线程与前台任务之间通过 `Arc<RwLock<DownloadProgress>>` 共享进度，通过 `std::sync::mpsc` 发送最终结果（`Result<String, CoreManagerError>`）。
   - 前台任务每 100 ms 读取一次共享进度，调用 `this.update(&mut cx, ...)` 更新 `App` 状态并 `cx.notify()`。
   - 收到结果后：
     - 成功：设置 `initialization = NotNeeded`，`current_page = Page::Dashboard`。
     - 失败：设置 `initialization = Failed(err.to_string())`。

3. **重试**：
   - 页面上的“重试”按钮调用 `App` 的 listener，重新触发下载任务。

## 错误与空状态

| 场景 | 页面表现 |
|---|---|
| 已安装 | 直接显示 Dashboard |
| 正在检测 | 显示“检查核心组件中…” |
| 下载中 | 显示版本号、已下载/总大小、百分比进度条 |
| 网络/API 失败 | 显示错误文本 + 重试按钮 |
| Asset 不存在 | 显示“未找到适合本平台的 mihomo 版本” + 重试 |
| 写入/解压失败 | 显示具体 IO 错误 + 重试 |

## 下载与安装逻辑

### 平台选择

- `std::env::consts::OS` → mihomo OS：`macos`→`darwin`，`linux`→`linux`，`windows`→`windows`。
- `std::env::consts::ARCH` → mihomo arch：`x86_64`→`amd64`，`aarch64`→`arm64`，`x86`→`386`。
- `amd64` 时通过 `is_x86_feature_detected!` 检测特性，按以下规则选择 tag：
  - 支持 AVX2 + BMI2 + FMA + LZCNT + MOVBE → `v3`
  - 仅支持 SSE4.2 + POPCNT → `v2`
  - 否则 → `compatible`
- 扩展名：Windows `.zip`，其他 `.gz`。

### 文件名模式

```text
mihomo-{os}-{arch}[-{level}]-{tag}.{ext}
```

示例：
- `mihomo-darwin-arm64-v1.19.33.gz`
- `mihomo-linux-amd64-v3-v1.19.33.gz`
- `mihomo-windows-amd64-compatible-v1.19.33.zip`

### 安装步骤

1. `GET https://api.github.com/repos/MetaCubeX/mihomo/releases/latest`。
2. 解析 `tag_name` 与 `assets` 列表。
3. 按名称匹配 Asset，取得 `browser_download_url`。
4. 流式下载到临时文件（`core/mihomo.tmp`）。
5. 解压：
   - `.gz`：使用 `flate2::read::GzDecoder` 解压为 `core/mihomo`。
   - `.zip`：使用 `zip` 读取压缩包并提取 `mihomo.exe`。
6. 删除临时文件。
7. Unix 设置可执行权限 `0o755`。
8. 返回版本号（`tag_name`）。

> 后来这一段落盘方式改了：压缩包下到 `core/mihomo.download`、解到 `core/mihomo.new`，
> 整份写好、内核停下之后才 `rename` 到 `mihomo.exe` —— 内核运行时更新不再报 `os error 32`。
> 现在的做法见 `docs/designs/kernel-update-file-busy.md`；上面第 4–7 步是这份设计写下时的样子。

## 测试策略

- `platform.rs`：为常见平台组合断言 Asset 名称。
- `download.rs`：用本地 JSON 字符串测试 Release 解析与 Asset 查找。
- 网络下载测试标记 `#[ignore]` 并在本地手动执行。
- UI 渲染不直接测试，通过 `cargo check` 保证类型正确。

## 技术依赖

- `reqwest`（`blocking`、`json`、`rustls-tls`）：GitHub API 与二进制下载。
- `serde` + `serde_json`：解析 Release JSON。
- `flate2`：解压 `.gz`。
- `zip`：解压 Windows `.zip`。

## 与现有架构的兼容

- 不修改 `ui/workspace.rs` 的职责，仅新增 `Page::Initialization` 路由。
- `features/core_manager` 不依赖任何 UI 模块，便于独立测试与后续复用。
- `App` 作为导航与初始化状态的唯一所有者，符合现有 `app.rs` 设计。
