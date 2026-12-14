# ClashHub 的站点

这是 GitHub Pages 上那份介绍站的源码：Nuxt + Nuxt UI 的 docs 模板，内容在 `content/` 下（Markdown），
截图在 `public/shots/` 下。

```bash
pnpm install --frozen-lockfile
pnpm dev       # 本地预览（http://localhost:3000）
pnpm generate  # 生成静态文件到 .output/public
```

发布由 `.github/workflows/docs.yml` 负责：推 `v*` tag 时构建并发布。发布时把
`NUXT_APP_BASE_URL` 设成 `/<仓库名>/`（GitHub Pages 的项目站都在仓库名下面）。

本地想看「发布时那样」（带前缀）的话，用仓库根目录 `.tools/shots/serve-site.js` 把产物挂起来：

```bash
node ../.tools/shots/serve-site.js .output/public   # http://127.0.0.1:4321/clashhub/
```

## 关于模板

站点的脚手架来自 [nuxt-ui-templates/docs](https://github.com/nuxt-ui-templates/docs)（MIT），
那份许可全文保留在 `LICENSE` 里，只覆盖模板自带的代码。站点里的文案与截图属于本仓库，
按仓库根目录的 AGPL-3.0 发布。

## 截图怎么来的

用**隔离的数据目录**跑同一个程序：只改子进程的 `APPDATA`，里面放一份手写的假订阅与假节点，
再把地址报告的缓存换成测试地址（`203.0.113.7`）。所以这里出现的订阅名、节点名、地址都是编的。
细的做法在 `../docs/designs/github-pages-site.md`。

## 依赖

- Node 22（LTS），版本写在工作流里。
- `@nuxt/content` 构建时要 `better-sqlite3`（原生模块，已在 `devDependencies`）。
- 版本由 `pnpm-lock.yaml` 锁死，CI 用 `--frozen-lockfile`。
