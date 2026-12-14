# 设计：macOS 产物打成 dmg

## 问题

macOS 现在只交一个 `.app` 目录，发布时由 CI 临时 zip。用户下载 zip 后要自己解压、
自己把 app 拖进「应用程序」，而 zip 解压出来还多一层目录，第一次用的人容易直接在下载目录里双击运行，
之后 Gatekeeper 的隔离属性与「应用在哪里」都会变得混乱。dmg 是 macOS 上装应用的常规容器：
打开镜像、把图标拖到 `Applications` 快捷方式上，就是装好了。

## 决定

1. **打 dmg 的地方就放在构建脚本里**，而不是 CI：脚本本来就在组 `.app`，镜像只是最后一步；
   本地打包和 CI 打包走同一条路径，不会出现「本地能出 dmg、CI 出的是 zip」。
2. **先签名，后打镜像**：`codesign` 作用于 `ClashHub.app`，dmg 只是容器。
   顺序反了会把 bundle 的签名破坏掉。
3. **镜像里放两样东西**：`ClashHub.app` 和指向 `/Applications` 的软链接。
   这就是「拖一下装好」的布局。
4. **名字与 Windows/Linux 同构**：`ClashHub-<版本>-macos-<架构>.dmg`（架构取 `uname -m`：`arm64` / `x86_64`）。
   程序自更新按这个名字挑资产，三处（脚本、CI、自更新）用同一个约定。
5. **CI 只负责上传**：job 不再自己 zip，改为收 `dist/*.dmg`；artifact 收 dmg（另附 `.app` 便于排查）。
6. **不签名镜像、不公证**：需要开发者证书，属于分发策略而不是这次的目标；文档写明这是已知限制。

## 命令的形状

```bash
# 打之前先把同名的残留卷卸掉，避免 hdiutil 报「资源忙」
hdiutil detach "/Volumes/$APP_NAME" >/dev/null 2>&1 || true
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
```

- `-format UDZO`：压缩只读镜像，是分发用的格式。
- `-ov`：同名文件直接覆盖（重新构建时不报错）。
- 暂存目录 `dist/dmg-stage` 打完就删。

## 错误与空状态

- 没有 `hdiutil`：脚本已有的 `missing` 机制会说明缺什么、怎么装。
- `hdiutil create` 失败：脚本 `set -e` 直接退出，不留下半个 dmg（先删旧文件再创建）。

## 测试策略

- 本机 Windows，跑不了 `hdiutil`。能做的是 `bash -n` 语法检查 + 参数逐条核对。
- 真跑要等 CI（push 到 main）或 macOS 机器上手动跑一次；本轮不 push，因此标注**未验证**。
