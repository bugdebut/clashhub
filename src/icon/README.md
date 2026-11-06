# CatHead v4 · 几何猫头

按你给的参考形象重做的一套图标。这版**不是手描的**——我把参考图当图纸量了一遍：

1. 逐行扫描参考图，提取蓝色轮廓的**真实边界采样点**
2. 识别出 12 条结构边（耳缘、额、吻、下颌、颈、颚线、缺口…）和 1 个眼孔
3. 每条边用**最小二乘拟合**成贝塞尔曲线，再做局部精修
4. 与原图做 IoU 校验：**98.67%**

所以形状是**量出来的**，不是"看着像"。

![对比](preview/13-reference-vs-rebuilt.png)

---

## 相对参考图的两处刻意改动

| 改动 | 原因 |
|---|---|
| **眼睛下方的白色缺口被填平** | 参考图里下颌与颈部之间有一道 V 形白槽。单独看它是设计语言，但**裁到头部**之后它就变成"脸上一块洞"。填掉之后头部是一整块，眼睛成为唯一的负形。 |
| **裁到头部，长尾切掉** | 参考图下面那条长长的颈部飘带超出取景框，裁掉后标记就是一个"头"，而不是"头+尾巴"。 |

![填平前后](preview/15-notch-filled.png)

对比数据（参考图 vs 最终形状，仅取头部区域）：

- **IoU = 93.27%**
- 差异构成：填平缺口 **+14 992 px**，拟合边界误差 **−1 979 px**（占形状 0.7%）
- 纯拟合精度（未做上述改动时）**IoU = 98.67%**

改动是**可逆的**，都写在 `build/geom3.py` 顶部：

```python
_NOTCH  = "C802.8 769.3 836.8 728.7 866.0 688.0 L844.0 688.0 C687.1 728.7 684.5 769.3 625.0 810.0"
_FILLED = "C700.0 872.0 680.0 856.0 625.0 810.0"
OUTER   = FIT["outer"].replace(_NOTCH, _FILLED)
CROP_Y  = 822.0     # 取景框下沿（参考坐标系）
```

---

## 文件清单

```
macos/
  CatHead.icns              主用 .icns（蓝底 + 象牙白猫，11 个尺寸档）
  CatHead-light.icns        浅底版 .icns（白底 + 品牌蓝猫，与参考图一致）
  CatHead.iconset/          iconutil 源目录（蓝底）
  CatHead-light.iconset/    iconutil 源目录（浅底）
  icons/                    各尺寸扁平 PNG（蓝底 icon_*、浅底 icon-light_*）
  menubar/
    CatHeadTemplate.png     菜单栏 16×16（1x，纯黑 mask + alpha）
    CatHeadTemplate@2x.png  菜单栏 32×32（2x）

windows/
  CatHead.ico               系统托盘 16/20/24/32/48/64（黑色字形）
  CatHead-white.ico         系统托盘 16/20/24/32/48/64（白色字形，深色任务栏用）
  CatHead-color.ico         彩色版 16/24/32/48/64/128/256（exe / 任务栏）
  CatHead-color-light.ico   浅底版彩色图标
  tray/                     对应 PNG 单图

src/                        可编辑的 SVG 源文件
web/                        favicon / 网页用 PNG
build/                      重新生成全部产物的脚本（含参考图与拟合脚本）
preview/                    各尺寸与真实场景对照图
```

---

## 设计要点

| 项 | 值 |
|---|---|
| 品牌蓝 | `#0B5BF2` → `#0340CE`（渐变），光晕 `#2E7BFF` |
| 象牙白 | `#FAF7F2` |
| 浅底 | `#FFFFFF` → `#E9EEF8` |
| 画布 | 1024×1024，squircle 圆角 228（22.37%） |
| 标记缩放 | 0.92，落在圆角矩形直边内 |
| 取景框 | 参考坐标系 `y ≤ 822`（长尾切掉） |
| 可见轮廓 | x 392…1086，y 185…822 |
| 菜单栏取景 | `viewBox="360 150 760 720"` |
| 眼孔 | 单个镂空杏仁，随尺寸放大 1.0× / 1.08× / 1.22× |

**形状结构**（参考坐标系 1254×1254，脚本自动拟合）：

- 一个闭合外轮廓 + 一个眼孔，用 `fill-rule="evenodd"` 挖空
- 11 段贝塞尔：耳缘 / 眉弓 / 额 / 吻 / 下颌 / 胸 / 颈前 / 颈后 / 颚线 / 后脑 / 下颌补白
- 取景框下沿用 `clipPath` 切掉颈部飘带，所有尺寸一致

**尺寸分档**：

| 档位 | 尺寸 | 处理 |
|---|---|---|
| full | ≥128px | 眼孔 1.0× |
| simple | 64px | 眼孔放大 1.08× |
| tiny | 16 / 32px | 眼孔放大 1.22×（否则 16px 下眼孔只剩一个灰点） |

---

## macOS

### 1. 应用图标

**Xcode**：把 `macos/CatHead.iconset/` 拖进 Assets.xcassets 的 AppIcon。

**命令行**（在 macOS 上重新打包）：

```bash
iconutil -c icns CatHead.iconset -o CatHead.icns
```

**手动指定**：把 `CatHead.icns` 放进 `YourApp.app/Contents/Resources/`，然后：

```xml
<key>CFBundleIconFile</key>
<string>CatHead</string>
```

想要浅底版就用 `CatHead-light.icns` + `CFBundleIconFile` = `CatHead-light`。

### 2. 菜单栏图标

菜单栏图标必须用 **模板图（template image）**：纯黑 + alpha，macOS 自动适配浅色/深色模式、反色、禁用态。

**SwiftUI**：

```swift
import SwiftUI

@main
struct CatHeadApp: App {
    var body: some Scene {
        MenuBarExtra("CatHead", systemImage: "cat") {
            Button("设置") { }
            Divider()
            Button("退出") { NSApplication.shared.terminate(nil) }
        }
    }
}
```

**AppKit（可完全控制图标）**：

```swift
import AppKit

final class StatusItemController {
    private let statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)

    func setup() {
        guard let button = statusItem.button else { return }

        // 从 bundle 读取（同名 @2x 会被系统自动挑选）
        let image = NSImage(named: "CatHeadTemplate")
        image?.isTemplate = true          // ← 关键：交给系统反色
        image?.size = NSSize(width: 16, height: 16)

        button.image = image
        button.target = self
        button.action = #selector(toggled)
    }

    @objc private func toggled() { }
}
```

把 `macos/menubar/CatHeadTemplate.png` 和 `CatHeadTemplate@2x.png` 加进 target 的 **Copy Bundle Resources**。

**Objective-C**：

```objc
NSStatusItem *item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSStatusItemSquareLength];
NSImage *img = [NSImage imageNamed:@"CatHeadTemplate"];
img.template = YES;
img.size = NSMakeSize(16, 16);
item.button.image = img;
```

> ⚠️ 别忘了 `isTemplate = YES`。少了这行，深色模式下菜单栏上就是一团黑。

---

## Windows

### 系统托盘

托盘图标用 **单色 + alpha**。Windows 不会自动反色，需要自己按任务栏深浅切换资源。

**C++ / Win32**：

```cpp
#include <windows.h>
#include <shellapi.h>

NOTIFYICONDATAW nid = { sizeof(nid) };
nid.hWnd = hWnd;
nid.uID  = 1;
nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
nid.uCallbackMessage = WM_APP + 1;
wcscpy_s(nid.szTip, L"CatHead");

// 浅色任务栏用黑色字形
nid.hIcon = LoadIconW(hInst, MAKEINTRESOURCEW(IDI_TRAY_BLACK));
Shell_NotifyIconW(NIM_ADD, &nid);

// 响应系统主题变化，切换黑/白资源
case WM_SETTINGCHANGE:
    if (lParam && wcscmp((LPCWSTR)lParam, L"ImmersiveColorSet") == 0) {
        nid.hIcon = IsDarkTaskbar()
            ? LoadIconW(hInst, MAKEINTRESOURCEW(IDI_TRAY_WHITE))
            : LoadIconW(hInst, MAKEINTRESOURCEW(IDI_TRAY_BLACK));
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
    break;
```

判断深色任务栏：

```cpp
bool IsDarkTaskbar() {
    DWORD value = 0; DWORD size = sizeof(value);
    if (RegGetValueW(HKEY_CURRENT_USER,
            L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr, &value, &size) == ERROR_SUCCESS)
        return value == 0;          // 0 = 深色
    return false;
}
```

把 `windows/CatHead.ico`（黑）和 `CatHead-white.ico`（白）作为资源嵌入，
托盘图标建议只用 16/20/24 三档显示。

**C# / WPF · WinForms**：

```csharp
notifyIcon.Icon = new System.Drawing.Icon("CatHead.ico");          // 浅色任务栏
notifyIcon.Icon = new System.Drawing.Icon("CatHead-white.ico");    // 深色任务栏
```

**Python (PySide6 / PyQt)**：

```python
from PySide6.QtGui import QIcon, QAction
from PySide6.QtWidgets import QSystemTrayIcon

action = QAction("CatHead", app)
action.setIcon(QIcon("CatHead.ico"))
tray = QSystemTrayIcon(action)
tray.show()
```

### 应用 / exe 图标

`windows/CatHead-color.ico` 直接用作 exe、任务栏、快捷方式图标。

---

## Electron / Tauri

**Electron**：

```js
// build.mac.icon = 'build/CatHead.icns'
// build.win.icon  = 'build/CatHead-color.ico'
const { Tray, nativeImage } = require('electron')
const tray = new Tray(nativeImage.createFromPath('build/CatHead.png'))
```

macOS 托盘请用 `src/cat-head-mono.svg` 或 `macos/menubar/CatHeadTemplate.png`。

**Tauri (v2)**：

```jsonc
{
  "bundle": {
    "icon": ["icons/CatHead.icns", "icons/CatHead-color.ico"],
    "macOS": { "minimumSystemVersion": "10.13" }
  }
}
```

```rust
let mut tray = TrayIconBuilder::new()
    .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/CatHead.png"))?)
    .build()?;
```

---

## 二次设计 / 重新生成

改配色：动 `build/geom3.py` 顶部的色板常量。

改形状：改 `build/ref/fit.py` 里的结构定义（各段的 y 分界、锚点取哪一行），
重跑拟合，再用 `build/ref/fitted.json` 喂给 `geom3.py`。

```bash
cd build
pip install pillow
npm install @resvg/resvg-js

python3 ref/fit.py          # 重新测量参考图并拟合贝塞尔 -> ref/fitted.json
python3 build3.py           # 生成 SVG + manifest
node render.js              # 渲染 PNG
python3 pack3.py            # 打包 .icns / .ico
python3 verify3.py          # 校验容器格式
```

### 改动开关

| 想干嘛 | 改哪里 |
|---|---|
| 恢复参考图的白色缺口 | `geom3.py` 里 `OUTER` 改回 `FIT["outer"]` |
| 调整裁切位置 | `geom3.py` 的 `CROP_Y` |
| 调整缺口填充弧度 | `geom3.py` 的 `_FILLED` |
| 调整标记大小/位置 | `geom3.py` 的 `ICON_SCALE` / `ICON_TX` / `ICON_TY` |
| 调整菜单栏留白 | `geom3.py` 的 `MONO_VB` |

### 拟合脚本的工作原理

`ref/fit.py` 的思路是"量 → 拟合"而不是"描"：

1. `row_segs(y)` 扫出每一行蓝色像素的连续区间（形状在此行可能是 1 段或 2 段）
2. 每个结构边绑定一个边界访问器（`edge_right` / `edge_left_seg_right` …）
3. 锚点必须取在**分段结构不突变**的行上——这一条踩过坑：y=811 和 y=687
   恰好是分割/合并的过渡行，在那里取锚点会取到完全错误的点
4. 拟合：先在归一化 y 参数下做 SVD 最小二乘（避开 2×2 正规方程在近共线基下的病态），
   再做有界的局部精修，并强制 y(t) 单调（否则二分求 t 会落到错误的分支上）

`ref/image.png` 是原始参考图，`ref/fitted.json` 是拟合结果，`ref/compare.png` 是叠加对比。

---

## 已校验

- `.icns`：两个文件各 11 个 chunk 全部解码成功，尺寸与 Apple 规范一一对应
- `.ico`：目录项与内嵌位图尺寸一致；托盘字形验证为**纯单色 + alpha**
- 菜单栏模板图：16×16 与 32×32 均为 RGBA、**纯黑 mask**
- 形状保真度：拟合结果与参考图 **IoU = 98.67%**；填平缺口并裁切后，头部区域 **IoU = 93.27%**
