# 计划：内核下载的解压与按 CPU 选版本

## 目标

1. 初始化下载 mihomo 时不再报「decompression failed: entry mihomo.exe: specified file not found in archive」。
2. 按 CPU 自动挑最好的内核版本（v3 / v2 / v1 / compatible），发布里没有那一档时也能装上。

## 依据

- 本机下载 `mihomo-windows-amd64-v3-v1.19.34.zip` 后，压缩包里只有一个文件，名字是 `mihomo-windows-amd64-v3.exe`；程序却按固定名字 `mihomo.exe` 去找，于是找不到。
- 命名规则是「资源名去掉版本号，加 `.exe`」：`mihomo-windows-amd64-v3-v1.19.34.zip` → `mihomo-windows-amd64-v3.exe`；`mihomo-windows-amd64-compatible-v1.19.34.zip` → `mihomo-windows-amd64-compatible.exe`。
- `src/features/core_manager/platform.rs` 已经在按 CPU 特性选档位（`detect_amd64_level_tag`），但资源名写死成一个档位：发布里没有那个档位的资源时就没有东西可下。

## 范围

| 改动 | 文件 |
| --- | --- |
| 压缩包里的文件怎么找 | `src/features/core_manager/download.rs` |
| 档位与资源名 | `src/features/core_manager/platform.rs` |

## 步骤

1. 测试先行：压缩包里名字不一样时也能装出来；名字对得上时也装得出来；资源按最好的档位往下找；CPU 是 v3 时找的顺序是 v3、v2、v1、compatible、无档位。
2. 实现上面两条。
3. 门禁：fmt、check、test、clippy。
4. 在 Windows 上真下载一次内核，确认装出来的是 v3 档（`GOAMD64=v3`）。

## 风险

- 压缩包里可能有别的文件（macOS 的 `__MACOSX/` 目录）：找第一个文件时要把目录和这些条目排除。
- 档位往下降是安全的：v3 的内核在只支持 v2 的机器上跑不了，反过来可以。
