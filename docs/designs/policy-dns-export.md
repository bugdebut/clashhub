# 策略导入导出带上 DNS 分流：设计

## 数据模型

新增 `policy_presets::DnsSettings`，是一个透明包装的 YAML 映射：

```rust
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DnsSettings {
    values: serde_yaml::Mapping,
}
```

- 为什么要整段而不是逐项建模：`dns` 的 key 随内核版本增减，逐项建模等于替内核维护一份字段表，
  漏一个就少复制一项；映射能原样搬走任意 key 与它的嵌套结构。
- 为什么不再包一层 `Eq`：`serde_yaml::Value` 含浮点，只能给 `PartialEq`；`PolicyConfig`
  本来也没有 `Eq`，`GeoSettings` 的 `Eq` 不受影响。
- `PolicyConfig` 增加一段：

```rust
#[serde(default, skip_serializing_if = "DnsSettings::is_empty")]
pub dns: DnsSettings,
```

  为空时不出现在文件里，所以不带 DNS 的旧文件、内置默认策略、以及程序自己生成的段都不会多一行空壳。

## 清洗：节点解析器的两条

```rust
pub const NODE_NAMESERVERS: [&str; 2] = [
    "proxy-server-nameserver",
    "proxy-server-nameserver-policy",
];
```

- 这两条是程序从节点生成的（`runtime_config::generate_policy` 用节点的 `server` 域名当 key），
  导出会把节点的服务器地址送出去。
- `DnsSettings::capture` 与 `PolicyConfig::from_yaml` 都调用 `without_node_nameservers`：
  导出方向不漏，导入方向也不接受（手写的文件塞进来的这两条会被丢掉，和节点成员被丢掉是同一类处理）。
- `sharable()` 再洗一次，作为「导出文件不带节点」这条约定的最后一道。

## 差异

```rust
pub struct DnsDifference {
    pub path: String,        // "dns.<key>"，写回时直接当设置路径用
    pub label: String,       // 中文名，未知 key 用 key 本身
    pub current: String,     // 本机现在的值，摘要文本
    pub incoming: String,    // 文件里的值，摘要文本
    pub value: serde_yaml::Value, // 文件里的原值，写回用
}
```

- 粒度是 `dns` 的顶层 key：`nameserver-policy` 一整条、`fake-ip-filter` 一整条，
  而不是里面的单条规则。理由是它们彼此的语义成组（`fake-ip-filter` 与
  `fake-ip-filter-mode` 反过来读意思就变了），拆开选会出现「只翻了开关没换名单」的错配。
- 比较按 key 的名字排序，值不等就是一条。**文件没有的 key 不产生一条**：文件对它什么都没说，
  给一行「配置里的：没有」等于诱导用户把本机的这项清掉（`dns.enable` 清掉 = 内核用自己的默认 = DNS 关掉）。
  本机没有而文件有的 key 算一条，`当前` 显示「没有」。`DnsSettings::differences` 在整段为空时直接返回空。
- 摘要文本：标量取值；序列取「N 项」加前两项；映射取「N 项」。完整内容在对话框上方的 diff 里看。
- 空 key 与含 `.` 的 key 不产生差异行：写回路径是 `dns.<key>`，带点会拼成别的路径。
  这类 key 极罕见（合法的内核 key 都不带点），跳过比猜安全。

## 读取与写回

- 读：`MihomoSettings::mapping_at(path)`，走 `config_support::value_at`，不 panic；
  `dns` 不存在时空映射。
- 写：`MihomoSettings::replace_at(path, Value)`，复用私有的 `set_value(..., debounce = false)`：
  立刻写 `settings.yaml` 的覆盖值并重生成 `runtime.yaml`，与 `set_bool` / `set_text` 同一条路。
- 写回的是整棵子树，不是标量：`nameserver-policy` 是映射，`fake-ip-filter` 是序列，
  `set_text` / `set_list` 表达不了。
- 覆盖值等于程序默认值时会被 `difference` 抵消掉，写进 `settings.yaml` 的只是与默认不同的部分，
  这和页面上改其它选项的行为一致。

## 流程

1. **导出**：`current_policy_config` 采 `geo` 与 `dns`（`MihomoSettings::mapping_at("dns")`
   → `DnsSettings::capture`）→ `capture` 装进文件 → `sharable()` → `to_yaml()`。
   已存预设导出：读文件 → `from_yaml`（顺带清洗）→ `sharable` → `to_yaml`。
   内置默认策略：`default_policy::preset(geo)` 的 `dns` 为空，不写这一段——那台机器上本来就是程序的默认 DNS。
2. **导入预读**（对话框）：`config.geo.differences` 与 `config.dns.differences` 都不为空才提示。
3. **导入确认**：`PendingImport` 带 `dns_differences`；每条的 `choices` 以 `dns.<key>` 为键，
   默认 `MergeChoice::Current`。确认时先按 geo 写标量，再按 DNS 写子树，最后 `regenerate_runtime`，
   然后把配置存进策略管理（`keep_policy_config` 写回时也带着 DNS 段）。
4. **应用预设**：不变，只带走出口分组、策略组、路由规则。

## 界面

- 确认对话框（`src/pages/policy_groups/presets.rs` 的 `confirmation_view`）：
  geo 的行之后加一个「DNS 分流」分组，每一行仍是「当前 / 配置里的」两个按钮，复用同一段渲染。
- Diff 组件的两侧文本改为 `policy_presets::settings_yaml(geo, dns)`，即把 `geo` 与 `dns`
  装进同一个映射再序列化，这样一份 diff 里能看到两部分的全部差异。
- 说明文字补一句：`proxy-server-nameserver` 与 `proxy-server-nameserver-policy` 由节点生成，
  不随文件走；导入方沿用自己的那条。
- 策略管理列表的标签从「geo 设置与现在不同」改为「设置与现在不同」，判据是 geo 或 DNS 任一有差异。
- 空状态：文件没有 `dns` 段（旧文件、内置策略）时不出分组、不出行。

## 错误与边界

- 写回失败走 `MihomoSettings::persistence_error`（页面已有的提示位），不静默吞。
- 值里出现内核不接受的东西时不在这里拦：配置的合法性由内核在应用/启动时校验，
  和页面上手工改设置同一条路径。
- 文件里 `dns` 不是映射（例如写成一个字符串）：`serde_yaml` 反序列化到 `Mapping` 会报错，
  整份文件按「配置文件无法解析」处理，不半读半丢。

## 测试策略

- `policy_presets`：`capture` 剔除两条节点解析器、其余原样；`from_yaml` 同样剔除；
  `sharable` 之后仍不带；`to_yaml` → `from_yaml` 往返相等；`dns` 为空时文件里没有 `dns:`；
  差异按 key 生成、默认值不存在；
- `mihomo_config`：`replace_at` 写一个映射子树后 `runtime_value` 里能看到，且与默认相同的值不进覆盖值。
- 门禁 `scripts/check.ps1`（fmt / check / test / clippy），报真实退出码。

## 风险

- **手写 key 的泄漏边界**：程序生成的 `nameserver-policy` 只进 `runtime.yaml`，
  `take_custom` 又把生成的两条 nameserver 从回读里剔掉，所以 `settings.yaml` 里的 `dns` 都是用户手写的。
  用户若把节点域名手写进 `nameserver-policy`，导出会带上；不猜、不改用户内容。
- **`respect-rules` 的耦合**：它依赖 `proxy-server-nameserver`，而后者不导出；导入方沿用自己的。
  两边不同时，分流结果可能不同——这是本轮明确接受的取舍，写在对话框说明里。
- **`listen` 一类本机项**：随整段出现，逐条选择默认「当前」，不主动覆盖。

## 落地记录（2026-12-14）

- 新增 `DnsSettings` / `DnsDifference` / `settings_yaml` / `NODE_NAMESERVERS`；
  `PolicyConfig` 增加 `dns` 段，`capture` 增参，`from_yaml` 清洗，`sharable` 再洗一次。
- `GeoSettings` 补 `geosite-matcher`（`GEOSITE` 规则用它匹配，属于「用 geo 的设置」）。
- `MihomoSettings::mapping_at` 与 `replace_at` 两个口。
- `app.rs`：`current_dns_settings`、`current_policy_config`、`import_policy_config`、
  `confirm_policy_import` 与 `PendingImport`。
- `presets.rs`：确认对话框的「DNS 分流」分组（geo 的行之后）、`merge_row` 改成收四段文本、
  diff 文本，以及把「geo 设置与现在不同」改成「设置与现在不同」并让判据兼顾 DNS。
- **内置默认策略的 `dns` 是空的**：那一份是程序自己的默认策略，机器上本来就按程序的默认 DNS 走；
  要分享「你这台机器现在这套分流」，走「保存当前配置 → 导出」（保存会连 DNS 一起捕获）。导出对话框
  也能直接导「默认策略」，那份文件不含 `dns:`，导入方不会被改 DNS。
- **文件没有的 DNS 项不产生行**：文件对它什么都没说，给一行「配置里的：没有」等于诱导用户清掉本机这项
  （`dns.enable` 清掉 = 内核用自己的默认 = DNS 关掉）。本机没有、文件有的项算一条，`当前` 显示「没有」。
- **差异行区域封顶滚动**：DNS 整段的差异行可能二十来条，加上 geo 的六条，不封顶会把确认按钮顶出对话框；
  现在 `max_h(260)` + 纵向滚动，和策略管理列表的预设列表同一个做法。
- **空段不制造差异**：`DnsSettings::differences` 在文件没有 `dns:` 段时直接返回空 —— 旧文件与内置
  默认策略的 DNS 是空的，不加这一条会把本机每一个选项都算成「配置里的：没有」，等于诱导用户清掉 DNS。
- `GeoSettings::to_yaml` 被 `settings_yaml` 取代后没有调用者，删掉了（连同它的测试）；
  `DnsSettings` 的 `len` 与 `to_yaml` 同样没被用到，一并删掉，免得 `-D warnings` 的门禁报死代码。
- 测试：`policy_presets` 新增 6 条（不带节点解析器、两个方向都清洗、空段无差异、逐条差异、
  带点的 key 不写回、`geosite-matcher` 属于 geo、两个设置合成一份 diff 文本）；`mihomo_config`
  新增 1 条（子树写入与 `mapping_at`）。
- 未在真机上点过对话框：本轮只跑了单元测试与门禁，界面路径（导入 → 确认 → 写回 `runtime.yaml`）
  **没有手动验证**，理由是不去动用户正在跑的内核与配置。
- **真机补验（2026-12-15，Windows，隔离数据目录 + debug 构建）**：确认界面的「DNS 分流：每一项保留哪一边」
  分组随条目区滚动出现 ✓，fake-ip 名单 / take-ip 名单 / 哪些答案改用 fallback / 按域名或集合指定 DNS
  各带「当前 / 配置里的」按钮且默认「当前」✓；点 fake-ip 名单的「配置里的」选中态切换 ✓；
  「继续导入」生成预设 `import-dns-20261215-151643`（标签「设置与现在不同」✓），预设文件与
  `runtime.yaml` 的 `dns.fake-ip-filter` 均为所选的 `[geosite:gfw]` ✓，未改选的 `nameserver-policy`
  保持本机 3 项 ✓。步骤与证据见 `docs/plans/policy-dns-export.md`「真机补验」一节。
