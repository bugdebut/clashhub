# 设计：应用数据目录与主菜单简化

## 组件边界

- `core_manager` 是应用数据路径的唯一所有者，向下载、版本读取和安装检测提供统一路径。
- 不引入新的路径依赖库，使用 Rust 标准库和平台环境变量。
- 主菜单只渲染顶栏标题；页面导航全部归左侧 Sidebar 和 `App::current_page`。

## 路径规则

| 平台 | 应用数据根目录 |
|---|---|
| macOS | `$HOME/Library/Application Support/yanet-clash` |
| Linux | `$XDG_DATA_HOME/yanet-clash`，未设置时为 `$HOME/.local/share/yanet-clash` |
| Windows | `%APPDATA%/yanet-clash` |

内核目录为 `<应用数据根目录>/core`，二进制和下载临时文件均位于其中。后续配置目录或文件应继续从 `app_data_dir()` 派生，禁止重新使用当前工作目录。

## 错误与兼容

- 必需环境变量缺失时返回 `io::Error`，由现有下载错误界面展示。
- `is_mihomo_installed()` 在路径不可用时返回 false，随后初始化或版本读取会提供诊断。
- 不自动迁移仓库旧 `core/`，避免隐式复制或删除；新位置无内核时按现有初始化流程下载。

## 测试策略

- 现有版本解析、Release 和平台资产测试继续运行。
- 编译与静态检查覆盖路径 API 的所有调用点。
- 手动路径验证只检查推导，不触发真实下载或删除旧文件。
