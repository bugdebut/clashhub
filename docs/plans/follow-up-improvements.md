# 后续完善项（七件事，按顺序做）

这一轮是评审之后的收尾工作 ✓：七件事 ✓，一件一个提交 ✓。

## 完成情况

| 件 | 提交 |
| --- | --- |
| 1 内置预设 | `feat(policy-presets): 默认策略做成内置的预设` |
| 2 三个开关 | `feat(settings): 三个开关不再是摆设` |
| 3 规则集的提示 | `feat(routing-rules): 规则集的路径和重名说清楚` |
| 4 文档和地图 | `chore(docs): 地图和 README 对上实现` |
| 5 后台写运行时配置 | `feat(runtime): 运行时配置在后台写，写完内核自己重新读` |
| 6 CI 和页面测试 | `test(pages): 页面层有测试了，CI 也跑起来了` |
| 7 程序自己的更新检查 | `feat(about): 程序能查自己的新版本了` |

## 规划

**目标**

1. **默认策略做成内置预设** ✓：已经在用的机器 ✓ 也能一键拿到那套分组和规则 ✓。
2. **三个只存不用的开关** ✓：`订阅更新后重启内核` ✓、`静默启动` ✓ 接上 ✓；`开机自启动` ✓ 暂时置灰 ✓（登录项要系统权限 ✗）。
3. **规则集的提示** ✓：路径要说明只能在数据目录里 ✓；名字重名 ✓ 在编辑器里就说出来 ✓。
4. **文档和地图对齐** ✓：README 里过时的那句 ✓；两个遗留页面 ✓（`page.projects` ✗ `page.tasks` ✗）✓。
5. **运行时配置挪到后台线程** ✓：UI 线程 ✗ 不再读库写文件 ✓；写完 ✓ 内核自己重新读 ✓。
6. **CI** ✓ 和 **页面层的测试** ✓。
7. **程序自己的更新检查** ✓。

**验收标准**

1. 策略管理 ✓ 里的第一份是「默认策略」（内置 ✓）：能应用 ✓、不能删 ✓、能导出 ✓；
   应用之后 ✓ 机器上的分组和规则 ✓ 就是那一套 ✓（含规则集 ✓）✓。
2. 「订阅更新后重启内核」✓ 打开 ✓ 之后 ✓，订阅更新完 ✓ 内核会重启 ✓；
   「静默启动」✓ 打开 ✓ 之后 ✓，程序启动 ✓ 不弹窗口 ✓；
   「开机自启动」✓ 置灰 ✓ 并说明为什么 ✗。
3. 规则集的路径字段 ✓ 写着只能在数据目录里 ✓；填了别的 ✓ 保存前就拦下来 ✓；
   两个规则用同一个规则集名字 ✓ → 编辑器里 ✓ 就说重名 ✓。
4. README ✓ 不再说那句过时的话 ✓；`ui-regions.json` ✓ 和 `docs/ui-map.md` ✓ 里不再有那两个遗留页面 ✓。
5. 改设置 ✓、改分组 ✓ 的时候 ✓ UI 线程 ✓ 不再读库 ✗ 写文件 ✗（卡顿 ✗ 消失 ✓）。
6. `.github/workflows` ✓ 里有跑四个检查 ✓ 的工作流 ✓；页面层 ✓ 至少有渲染 ✓ 和交互 ✓ 的测试 ✓
   （`src/pages/render_tests.rs` ✓）。
7. 程序 ✓ 能查自己的新版本 ✓，有更新时 ✓ 在关于页 ✓ 说一声 ✓（查哪个仓库 ✓ 由配置说了算 ✓）。

**影响范围**

- 页面：`page.policy_groups` ✓（策略管理 ✓）、`page.settings` ✓（三个开关 ✓）、`page.about` ✓（更新检查 ✓）。
- 模块：`src/features/default_policy/` ✓、`src/features/policy_presets/` ✓、`src/features/application_config/` ✓、
  `src/features/routing_rules/` ✓、`src/app.rs` ✓、`src/pages/` ✓、`src/ui/` ✓、`.github/workflows/` ✓。

**风险**

- 应用配置 ✓ 会**替换** ✓ 机器上的分组和规则 ✓ → 应用前 ✓ 有内核的校验 ✓（`mihomo -t` ✓）✓。
- 运行时配置挪到后台 ✓ → 改完设置 ✓ 到写完文件 ✓ 之间 ✓ 有一小段时间 ✓ 页面还是旧的 ✓（要有提示 ✓）。
- CI 只有 macOS ✗ 能跑全 ✓ → Windows / Linux ✗ 还要手动 ✗。
- 更新检查 ✓ 要联网 ✗ → 断网时 ✓ 不能卡住 ✓。

**回退**

每一件都是单独的提交 ✓ → 可以单独回退 ✓。

## 设计

见 `docs/designs/follow-up-improvements.md` ✓。

## 编码

1. 内置预设 ✓。
2. 开关 ✓。
3. 规则集的提示 ✓。
4. 文档 ✓。
5. 后台生成 ✓。
6. CI ✓ 和页面测试 ✓。
7. 更新检查 ✓。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：内置预设 ✓ 能应用 ✓；开关 ✓ 生效 ✓。

## 文档

- `CHANGELOG.md` ✓
- `README.md` ✓
- `docs/ui-map.md` ✓、`ui-regions.json` ✓
- `docs/plans/follow-up-improvements.md` ✓、`docs/designs/follow-up-improvements.md` ✓
