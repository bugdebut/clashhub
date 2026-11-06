# 设计：应用图标与无终端窗口启动

## 图标的三层

macOS 上「应用图标」有三处来源，优先级从高到低：

1. **bundle 里的 `Info.plist`**（`CFBundleIconFile` → `Contents/Resources/*.icns`）。
   只有在 `.app` bundle 里才生效，也是 Finder、Dock、`open` 启动时的正式来源。
2. **`-[NSApplication setApplicationIconImage:]`**。运行时设置 Dock 里的图标，
   对**裸可执行文件**（没有 bundle）也能生效，是代码层唯一能补的��。
3. **窗口图标**（`WindowOptions::icon`）。只影响窗口左上角/标题栏，
   不影响 Dock。

因此本次同时做两件事：代码用 (2) 补上裸可执行文件的情况，打包脚本做 (1)
让 `.app` 拥有正式图标。

## 设计

### `src/tray.rs`

```text
APP_ICON (256x256 PNG) ──decode──► RgbaImage ──► NSImage ──► setApplicationIconImage:
```

- 图片直接从编译进可执行文件的 PNG 字节解码（`image` crate 已有）。
- 用 `NSData::with_bytes` + `NSImage::initWithData:` 得到 `NSImage`，
  不再写临时文件（原来写 `/tmp/yanet-clash-icon.png`）。
- 能力检测：`AnyClass::instance_method(sel!(setApplicationIconImage:))`。
  这里必须是**实例方法**检测；原来的 `class.responds_to(...)` 查的是类方法，
  永远为 `false`。
- `setApplicationIconImage:` 是 macOS 11+ 的接口；检测不到就静默跳过。

`WindowOptions::icon` 保持不变（`WindowOptions` 已经是
`gpui_kit::WindowOptions`，直接构造即可）。

### macOS 打包：`scripts/build-macos-app.sh`

```text
dist/Yanet-Clash.app/
└── Contents/
    ├── Info.plist
    ├── MacOS/Yanet-Clash          ← cargo build --release 的产物
    └── Resources/CatHead.icns     ← src/icon/macos/CatHead.icns
```

`Info.plist` 的关键字段：

| 键 | 值 | 作用 |
|---|---|---|
| `CFBundleIdentifier` | `com.yanet.clash` | bundle 标识 |
| `CFBundleName` / `CFBundleDisplayName` | `Yanet-Clash` | 名字 |
| `CFBundleExecutable` | `Yanet-Clash` | 可执行文件名 |
| `CFBundleIconFile` | `CatHead` | 图标文件（不含扩展名） |
| `CFBundlePackageType` | `APPL` | 应用类型 |
| `LSUIElement` | 不设置 | 需要 Dock 图标和菜单栏，所以**不是**后台应用 |

脚本流程：

1. `cargo build --release`；
2. 建 `dist/Yanet-Clash.app` 目录结构；
3. 复制可执行文件到 `Contents/MacOS/`；
4. 复制 `src/icon/macos/CatHead.icns` 到 `Contents/Resources/`；
5. 生成 `Info.plist`；
6. `codesign --force --deep --sign -`（ad-hoc 签名，避免 Gatekeeper 报
   「已损坏」；失败不致命）。

启动：`open dist/Yanet-Clash.app`。`open` 交给 LaunchServices，
**不会**附带终端窗口。

### Windows：无控制台 + 资源图标

`Cargo.toml`：

```toml
[package]
...
# 不弹控制台窗口
# (放在 [package] 下，实际写法见 Cargo.toml)
```

Rust 的 `windows_subsystem` 是 `[package]` 下的属性：

```toml
[package]
name = "yanet-clash"
windows_subsystem = "windows"
```

这会让 Windows 上的可执行文件不分配控制台。

图标资源用 `winres`（仅 `cfg(windows)` 生效）在 `build.rs` 里嵌入
`src/icon/windows/CatHead-color.ico`：

```rust
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("src/icon/windows/CatHead-color.ico");
        res.compile().unwrap();
    }
}
```

`winres` 放进 `[target.'cfg(target_os = "windows")'.build-dependencies]`，
所以 macOS/Linux 的构建不受影响。

### 边界

- 打包脚本不是 Rust 模块，不进 `src/`；它只做「复制文件 + 写 plist」。
- `src/tray.rs` 不负责打包，只负责运行时的图标与托盘。
- 应用数据目录仍由 `src/features/core_manager` 决定，打包不改变它。

## 错误处理

| 情况 | 行为 |
|---|---|
| PNG 解码失败 | 不设图标，静默继续（不阻塞启动） |
| `setApplicationIconImage:` 不存在（macOS 10.x） | 静默跳过 |
| `NSImage` 创建失败 | 静默跳过 |
| 打包时缺少 `icns` | 脚本报错退出，不产出半成品 bundle |
| `codesign` 失败 | 警告，不阻断 |

## 测试策略

- `cargo fmt --check` / `cargo check` / `cargo test` /
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 打包脚本做一次干跑，检查 `Info.plist` 的键值与 bundle 结构。
- 图标效果需要人眼确认（Dock 图标、窗口图标、托盘图标）。
- Windows 资源嵌入与 `windows_subsystem` 无法在本机（macOS）验证，记录待验证。
