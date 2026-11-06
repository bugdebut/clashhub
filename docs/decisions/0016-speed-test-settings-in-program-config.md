# 0016：测速的测试 URL 与超时保存在程序配置中

## 背景

单节点测速使用 mihomo 的 `GET /proxies/{name}/delay`，需要 `url` 与 `timeout` 参数。原实现把两者写死为常量。需求是在节点页快捷设置，并写入程序配置，默认值为 `https://www.gstatic.com/generate_204` 与 `5000` ms。

## 决策

1. 两个值保存在 `src/config/default.yaml` 的 `application` 段：`speed-test-url` 与 `speed-test-timeout`。它们属于应用的行为，不属于 mihomo 的配置，因此不写入 `settings.yaml` 或 `runtime.yaml`。
2. 通过 `ApplicationSettings` 的类型化 getter/setter 读写，与其他程序设置一致，覆盖值写入用户的程序配置文件。
3. 规范化在写入时完成：
   - URL 去除首尾空白，必须是绝对的 `http` 或 `https` URL。
   - 超时必须是整数，范围 1000–60000 ms。0 会让每次测试都失败；过大的值会让请求长时间挂起。
4. 节点页保存时先校验两个值，都通过才写入。超时无效时，URL 也不会被单独保存。
5. 测试 URL 与超时作为参数传入 `test_node_delay` 与 `delay_url`。HTTP 客户端超时为测试超时加 2 秒，使 mihomo 的超时先返回。
6. 结果说明中显示实际使用的 URL 与超时。
7. 没有引入新依赖。URL 校验使用 `reqwest::Url`，它已在项目中使用。

## 候选方案

- **写入 `settings.yaml`（mihomo 配置）**：该文件会被合并进 mihomo 的运行配置。测速参数不是 mihomo 的设置，写入会造成混淆。不采用。
- **写入 `runtime.yaml`**：每次保存都会被重新生成覆盖。不采用。
- **只保存在内存中**：重启后丢失，不满足需求。不采用。
- **程序配置（采用）**：与"自动更新间隔"等设置一致，持久化且不影响 mihomo。

## 后果

- 修改后立即用于之后的测速，不需要重启内核。
- 无效输入会被拒绝并显示原因，不会静默回退。
- 超时上限为 60 秒。需要更长的超时时需修改规范化范围。

## 回退

删除 `speed-test-*` 两个键与节点页的设置行，测速恢复为常量 `5000` ms 与默认 URL（需同时恢复常量）。
