# 0015：向 mihomo RESTful API 发送请求时使用 WHATWG URL 编码

## 背景

节点名称会出现在请求路径中（`/proxies/{name}/delay`），测试 URL 会出现在查询参数中。名称可能包含空格、`/`、`?`、`&`、`+`、`%` 与中文。编码错误会让请求访问错误的节点，或在 `&` 处被截断。

## 决策

1. 路径段与查询值的编码以 WHATWG 的 `encodeURIComponent` 为准：`A-Z a-z 0-9` 与 `- _ . ! ~ * ' ( )` 保持原样，其余字节按 UTF-8 编码为 `%XX`（大写十六进制）。
2. 只使用 WHATWG 编码，不使用 urlencode 或 form 编码。由 `features/mihomo_controller::encode_uri_component` 实现，不依赖 `url` 的路径编码器与 `query_pairs_mut`（后者把空格编码为 `+`，并且不编码 `=`、`&`）。
3. 最终的 URL 仍由 `url` crate（WHATWG 解析器）解析，但我们只用它的 `set_path` 与 `set_query` 写入已编码的字符串。
4. mihomo 的请求不得调用 `reqwest` 的 `.query()`、`.form()`。这两个方法会用 `serde_urlencoded`（form 编码）重新编码查询，违反本决策。请求通过 `client.get(url)` 原样发送。测试 `sends_bearer_secret_and_reads_the_delay` 在套接字上断言完整请求行。
5. 节点名称为 `.` 或 `..` 时直接报错，不发送请求。WHATWG 解析器会把这两个名称当作路径导航（即使编码为 `%2E`），无法指向节点。
6. 参考输出由 Node 22 的 WHATWG `URL` 与 `encodeURIComponent` 生成，并固化为测试（`matches_the_whatwg_reference_output`）。

## 候选方案

- **使用 `url` 的 `path_segments_mut` 与 `query_pairs_mut`**：`query_pairs_mut` 将空格编码为 `+`，与 `encodeURIComponent` 的 `%20` 不一致；路径段编码集也不足。不采用。
- **引入 `percent-encoding` 作为直接依赖**：它已在 `Cargo.lock` 中（作为传递依赖），但它是 WHATWG 的 `percent-encode` 集合的通用实现，需要自行选择编码集。本次规则只有几行，直接实现更清楚，也不改变依赖声明。
- **`reqwest` 的 `.query()`**：使用 `serde_urlencoded`，即 form 编码，空格为 `+`。违反本决策。

## 后果

- 所有包含特殊字符的节点名称都能正确寻址。
- 名称为 `.` 或 `..` 的节点无法测速，会显示错误原因。真实订阅中不太可能出现这种名称。

## 回退

无合适的回退方案：`url` 的编码器对 `&`、`=`、`+` 的处理不符合本决策。若需回退，应在节点名称中禁止这些字符，而不是改用 form 编码。

## 验证

- 测试：Node 参考输出的 7 个路径用例与 1 个查询用例全部一致；ASCII 原样字符集与参考一致；`.`、`..` 被拒绝；套接字上的完整请求行与参考一致。
