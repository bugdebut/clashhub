# GitHub Pages 文档站（Nuxt UI Docs）：规划

## 要解决的问题

仓库现在只有 README 里的一张功能表，加上 `docs/` 里写给开发者看的规划与设计。想了解这个程序的人
看不到界面长什么样，也不知道每个页面能做什么——README 里全是没有画面的名词。

目标：每次发布新 tag，自动把一份**中文介绍站**发到 GitHub Pages，带真实界面截图与功能说明。

## 范围

- **做**：`website/` 一个静态站点，基于官方 docs 模板（<https://nuxt.com/templates/nuxt-ui-docs>，
  源头 <https://github.com/nuxt-ui-templates/docs>）；中文文案；真实界面截图（假数据）；
  `.github/workflows/docs.yml` 在 tag 与手动触发时构建并发布；技术栈登记 + ADR + README 入口。
- **不做**：每个 tag 一份的多版本文档站（只保留最新一份，版本号写在页面上）；英文站；
  把 Node 接进 Rust 的四道门禁；用真实订阅/节点做截图。

## 验收标准

1. `pnpm build` 在本机跑通，产出 `.output/public`，`baseURL = /clashhub/` 下的静态资源路径正确。
2. `pnpm dev` 打开首页能看到中文功能说明与至少 6 张截图；截图里没有任何真实订阅名、节点名、域名或 IP。
3. 推送 `v*` tag 时 workflow 跑通并发布（首次需要仓库设置里把 Pages 的来源改成 GitHub Actions）。
4. Rust 侧零改动，四道门禁结果与改动前一致。

## 替代方案

| 方案 | 好处 | 不选的理由 |
|---|---|---|
| 手写静态 HTML + Pages | 不需要 Node | 模板化内容、侧栏、搜索、主题都要自己写，维护成本高 |
| VitePress | 依赖少、更快 | 用户点名要 Nuxt UI Docs 模板 |
| 单独一个仓库放站点 | 不给 Rust 仓库引 Node 工具链 | 每次发版要跨仓同步版本与截图，容易遗漏 |

## 风险

- **Node 工具链进入 Rust 仓库**：只在 `website/` 与 `.github/workflows/docs.yml` 里用，
  不进 Rust 门禁；`.tools/`、`node_modules/`、`.nuxt/`、`.output/` 都不进版本库。
- **供应链**：Nuxt 与 Nuxt UI 的依赖树很大，用 pnpm 锁版本（`pnpm-lock.yaml` 入库），
  CI 用 `--frozen-lockfile`；本轮只装 dev 依赖、不引任何运行时服务。
- **Pages 子路径**：项目站是 `/clashhub/`，`app.baseURL` 不设样式会全 404。
- **截图泄漏**：见下一节。这是本轮最容易出事的地方。
- **首次发布还需要一次人工设置**：仓库 Settings → Pages → Source 选 GitHub Actions。

## 截图的假数据（关键）

- 用**隔离的数据目录**启动程序：Windows 上 `app_data_dir()` 读的就是子进程的 `%APPDATA%`，
  所以只改子进程的环境变量（指向 `%TEMP%\clashhub-shots`），用户正在用的订阅、节点、策略一个字节都不碰。
- 假订阅用现成的「本地订阅」导入一份手写 YAML：编造的机场名、编造的节点名（如 `示例-东京-01`）、
  编造的流量与到期时间。
- 内核指到空闲端口（`mixed-port` 与 `external-controller` 都换掉），TUN 关掉，避免与正在运行的
  mihomo 抢端口；截完停掉这个隔离实例。
- 逐张检查：不出现真实订阅名、节点名、真实域名或 IP。

## 步骤

1. 脚手架：用官方 docs 模板生成 `website/`，清掉模板自带的示例内容。
2. 站点结构：首页（卖点 + 截图 + 下载 + 版本号）、功能页（概览 / 订阅 / 节点 / 分流策略 / 连接 / 日志 /
   测试 / 程序配置）、数据与隐私、常见问题。
3. 截图：隔离目录起程序 → 导入假订阅 → 逐页截图 → 存进 `website/public/shots/`。
4. 配置：`baseURL`、Pages 预设、`.nojekyll`、站点标题与导航。
5. CI：`.github/workflows/docs.yml`（`v*` tag + `workflow_dispatch`）→ `pnpm install --frozen-lockfile`
   → `pnpm build` → 发布 Pages。
6. 文档：`docs/technology/stack.md` 登记、`docs/decisions/0047-*`、README 加一行、`.gitignore`。
7. 验证：本地 build + `pnpm dev` 预览 + 浏览器截图核对；Rust 四道门禁重跑确认未受影响。

## 回退

删掉 `website/`、`.github/workflows/docs.yml`、`.gitignore` 里那几行、`stack.md` 与 ADR 的条目即可。
Rust 侧没有任何改动，程序行为不变。

## 结果（2026-12-14）

- 脚手架在 `website/` ✓（模板 MIT 的 `LICENSE` 保留 ✓），19 个路由 ✓ 预渲染成静态文件 ✓。
- 截图 7 张 ✓：概览 ✓、订阅 ✓、节点 ✓、策略组 ✓、连接 ✓、日志 ✓、程序配置 ✓ —— 全部来自隔离数据目录 ✓，
  只有假订阅（`a.yaml` / `b.yaml`）✓、假节点（12 + 6 个）✓、假地址（`203.0.113.7`）✓。
- 三处**没有**截图 ✓：策略视图 ✓（页签在自动化点击下切不过去 ✓）、测试 ✓（会读出真实出口地址 ✓）、
  菜单栏面板 ✓（要在托盘里点 ✓）；正文照写 ✓，只是没有图 ✓。
- 验证 ✓：`pnpm generate`（`NUXT_APP_BASE_URL=/clashhub/`）退出码 0 ✓；
  浏览器逐页打开 10 个页面 ✓，标题与一级标题都对 ✓；图片 `naturalWidth` 全部 > 0 ✓；
  图片宽度 754 = 容器 754 ✓、页面无横向溢出 ✓；`git add --dry-run website` 49 个文件 ✓，
  没有 `node_modules` ✓ / `.output` ✓ / `.nuxt` ✓。
- 四道门禁 ✓：`fmt` ✓ / `check` ✓ / `test` ✓（811 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓）/ `clippy` ✓，退出码都是 0 ✓。
- **没做的** ✓：发布工作流没有在 GitHub 上真跑过 ✓（只在本机生成与预览 ✓）；
  Pages 的 Source 要人工选一次 **GitHub Actions** ✓。
- 与本规划的两处不一致 ✓：截图脚本没有放进 `scripts/verify/` ✓（用的是 `.tools/shots/` ✓，
  见设计文档 ✓）；隔离目录放在仓库内的 `.tools/` ✓ 而不是 `%TEMP%` ✓（沙箱不许往工作区外递归写 ✓）。
