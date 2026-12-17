# 0047：每次发版用 nuxt-ui-docs 模板生成一个 GitHub Pages 站点

## 背景

程序有两个平台、十几个页面 ✓，README 只能写一段话 ✓、`docs/features-detail.md` 是一份长文 ✓ ——
第一次来的人要么读不进去 ✓，要么看不到界面长什么样 ✓。仓库里没有一处「照着图走一遍」的地方 ✓。

要求：**每次发布新 tag 时**，把一个介绍软件功能的站点发布到 GitHub Pages ✓；
截图可以按需要截软件界面 ✓，但**节点与订阅必须是假数据** ✓，不能把任何真实订阅、节点、
出口地址带进仓库 ✓（仓库是公开的 ✓，截图一旦进去就跟着 tag 一起永久留下 ✓）。

## 决策

1. **模板用官方的 `nuxt-ui-templates/docs`** ✓（https://nuxt.com/templates/nuxt-ui-docs ✓，
   MIT ✓）：侧栏 ✓、目录 ✓、深色模式 ✓、上一篇下一篇 ✓ 都是现成的 ✓；
   内容是一个目录一个 Markdown 文件 ✓，写中文不用碰组件 ✓。
2. **只保留一份最新站点** ✓，不是每个 tag 一份 ✓：地址固定 ✓，旧版不留 ✓。
   需要看某个版本做了什么，看 `CHANGELOG.md` 与 release 页 ✓。
3. **文案用中文** ✓（与 README ✓、`docs/` 一致 ✓）。
4. **删掉模板里跟站点无关的模块** ✓：`nuxt-og-image` ✓、`nuxt-llms` ✓、`nuxt-mcp-toolkit` ✓、
   `nuxt-agent-discovery` ✓、`@nuxt/eslint` ✓、`@nuxt/image` ✓ —— 它们要么要跑原生渲染 ✓，
   要么只在模板自己的演示里用得上 ✓。
5. **`baseURL` 由环境变量给** ✓（`NUXT_APP_BASE_URL` ✓）：本地是 `/` ✓，
   发布时是 `/<仓库名>/` ✓ —— GitHub Pages 的项目站就在这个路径下 ✓，
   写死的 `/` 会让所有链接和图片 404 ✓。Markdown 之间的链接由 NuxtLink 自己带上前缀 ✓，
   图片走一个 MDC 组件 `::shot{name="..."}` ✓，前缀在组件里拼 ✓。
6. **发布交给 GitHub Actions** ✓（`.github/workflows/docs.yml` ✓）：
   `push: tags: ['v*']` ✓ + 手动触发 ✓；pnpm ✓ + `pnpm generate` ✓ +
   `actions/upload-pages-artifact` ✓ + `actions/deploy-pages` ✓。
7. **tag 由工作流打出来** ✓，所以 `build.yml` 在发完 release 之后**按名字再叫一次** docs 工作流 ✓ ——
   用 `GITHUB_TOKEN` 打出来的 tag **不会**再触发别的工作流 ✓（GitHub 防递归 ✓），
   只写 `on: push: tags` 的话，发版之后站点永远不动 ✓，而且没有任何提示 ✓。
8. **截图来自隔离的数据目录** ✓：`APPDATA` 指到 `.tools/shots/appdata` ✓，
   订阅是本地 Node 服务发的一份假 YAML ✓（假机场 ✓、假节点名 ✓、假到期日 ✓），
   节点全部指向本地一个小的 CONNECT 代理 ✓（这样延迟数字是真的量出来的 ✓），
   出口报告是预置的假 JSON ✓（`203.0.113.7` ✓，文档段地址 ✓）。
   内核端口改成 17890–17893 ✓、关 TUN ✓、关 allow-lan ✓，不与正在用的实例抢端口 ✓。

## 候选方案与后果

- **VitePress / Astro Starlight / Docusaurus**（不采用）：都是好站点 ✓，但要另起一套主题 ✓，
  而且要求是「用 nuxt-ui-docs 这个模板」✓。
- **每个 tag 一份站点**（不采用）：`/v1.2.3/` 这样的静态目录能留历史 ✓，
  但每次发版多一份产物 ✓、Pages 的产物上限会被慢慢吃掉 ✓，而且没人维护旧版 ✓。
- **把 README 直接渲染成站点**（不采用）：一个页面 ✓，截图与侧栏都没有 ✓，
  正是「读不进去」的那一份 ✓。
- **截图用真实订阅、事后打码**（不采用）：打码会漏 ✓（节点名旁边就是延迟 ✓、卡片上有订阅地址 ✓），
  而且图片进 git 之后清洗不掉 ✓。假数据是从源头解决的 ✓。

## 风险与约束

- **`@nuxt/content` v3 要 `better-sqlite3`** ✓：它是原生模块 ✓，**构建期**用到 ✓（生成内容索引 ✓），
  运行时不需要 ✓（产物是静态文件 ✓）。本机 Node 26 有预编译包 ✓；CI 固定用 Node 22 ✓（LTS ✓）。
  没有预编译包的平台会退化成现编 ✓ —— 这一条**只在 Windows + Node 26 上验证过** ✓。
- **构建时要下载字体** ✓：`@nuxt/fonts` 从 `fonts.gstatic.com` 取 Public Sans ✓。
  它在构建期取一次 ✓、打进产物 ✓，站点自己不连 Google ✓；代价是**构建需要网络** ✓，
  中文正文用系统字体栈 ✓（没有下载中文字体 ✓，体积换来的 ✓）。
- **Pages 要手动开一次** ✓：仓库 Settings → Pages → Source 选 **GitHub Actions** ✓。
  不开的话工作流会失败在 `configure-pages` 那一步 ✓，提示是权限 ✓ 而不是「少了一步设置」✓。
- **截图的泄漏风险** ✓：只要有人拿真实数据目录截一张图放进去 ✓，前面所有约定都白做 ✓。
  这一版的做法是「截图只从隔离目录出」✓，**没有**在程序里加「打码导出」的功能 ✓；
  以后要自动化截图 ✓，得先把这个约定写成脚本 ✓。
- **站点不代替官方文档** ✓：`docs/` 仍然是设计、决策、规划的地方 ✓，
  `website/content/` 是给使用者看的 ✓，两边不互相引用 ✓。
- **依赖体积** ✓：`website/node_modules` 约 800 个包 ✓、已进 `.gitignore` ✓，
  仓库里只多出 `pnpm-lock.yaml` ✓（锁文件 ✓）。

## 验证

- `pnpm generate` 在 `NUXT_APP_BASE_URL=/clashhub/` 下跑通 ✓，产物在 `website/.output/public` ✓。
- 本地 `pnpm dev` 起站点 ✓，逐页看侧栏、目录、图片 ✓。
- 截图逐张检查：没有真实订阅地址 ✓、没有真实节点名 ✓、没有真实出口地址 ✓。
- `scripts/check.ps1` 四道门禁不受影响 ✓（站点不在 Rust 的构建里 ✓）。

## 关联

- `docs/plans/github-pages-site.md`
- `docs/designs/github-pages-site.md`
- `.github/workflows/docs.yml`
- `website/`
