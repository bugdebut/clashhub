# 分流策略的导入、导出与策略管理

## 目标

1. 策略视图页签增加「导入」「导出」，把路由规则、策略组、出口分组的设置搬到另一台机器上。
2. 导入时检查 geo 下载链接和 `geodata-mode` 与现有配置是否一致，不一致就问一句要不要继续。
3. 增加「分流策略管理」弹窗：保存现有配置，也可以应用别的配置；导入的配置先存进策略管理，不直接生效。
4. 导出的文件是明文 YAML。

## 验收标准

- 导出的文件是能直接读的 YAML，含 geo 设置、出口分组、策略组、路由规则四部分。
- 导入的 YAML 先进入策略管理列表，不动当前配置；要生效得在策略管理里点「应用」。
- 导入的 geo 设置和当前不一致时，用 diff 组件显示两边的差别，并让用户为每一项选择保留哪一边；选了「配置里的」的设置会写进 Mihomo 配置。
- 策略管理里能「保存当前配置」，也能「应用」某一份配置。
- 应用配置前问过内核（`mihomo -t`），内核不认就不写库，并把原因显示出来。
- `cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 文件格式

明文 YAML，一份文件就是一份完整的分流策略：

```yaml
version: 1
name: 我的配置
geo:
  geodata-mode: false
  geox-url:
    geoip: https://...
    geosite: https://...
    mmdb: https://...
    asn: https://...
exit-groups:      # 出口分组
  - id: g1
    name: 香港
    combinator: all
    conditions:
      - field: name
        operator: contains
        value: 香港
    kind: select
    params: { url: ..., interval: 300, tolerance: 50, lazy: true, strategy: consistent-hashing }
    enabled: true
    position: 0
policy-groups:    # 策略组
  - id: p1
    name: 我的策略
    kind: select
    params: { ... }
    enabled: true
    position: 0
    members:
      - source: group      # 出口分组
        reference: g1
      - source: node       # 单个节点
        reference: sub/01  # 本机的 id
        name: HK 01        # 内核认识的名字，迁移时按它找
rules:            # 路由规则
  - id: r1
    kind: domain-suffix
    value: google.com
    target: p1
    enabled: true
    position: 0
```

节点的 id 里带着订阅的 id，换台机器就对不上了，所以节点的成员另外记下节点的名字：
导入时先按 id 找，找不到就按名字在本机找一个节点顶上；都找不到就留着这个成员，
它会在生成运行时配置时被排除（和别的失效引用一样）。

## 存放

策略管理里的配置放在应用数据目录的 `policies/` 下，一份一个 YAML 文件，文件名就是配置名。

- 导出：写到用户指定的路径（默认也在 `policies/` 下），用来分享给别人。
- 导入：从用户指定的路径读，存一份到 `policies/` 下，成为策略管理里的一条。
- 策略管理：列出 `policies/` 下的文件，可以「应用」「删除」，也可以「保存当前配置」。

## geo 检查

规则里的 `GEOSITE`、`GEOIP`、`IP-ASN` 依赖 geo 数据，而 geo 数据从哪儿下载、
内核是按数据库读还是按文本读（`geodata-mode`），都写在 Mihomo 配置里。

导出时把这两样记进文件；导入时和当前配置比：

- `geodata-mode` 不同 → 同一条 `GEOSITE` 规则在两台机器上的结果可能不一样；
- `geox-url` 里任何一项不同 → 下载到的 geo 数据不是同一份。

有差别就弹窗：用 diff 组件把两边的 geo 设置摆在一起，每一项不一样的设置都能选保留哪一边，
默认保留当前；选了「配置里的」的那些设置在导入时写进 Mihomo 配置。然后把文件存进策略管理。
应用配置时，策略管理里也会给这类配置一个提示，让人知道它的 geo 设置和现在不一样。

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.policy_groups` | 策略视图页签增加导入 / 导出 / 策略管理入口与三个弹窗 |

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/features/policy_presets/` | 新增：配置文件的格式、读写、geo 比较、应用到数据库 |
| `src/pages/policy_groups/presets.rs` | 新增：导入 / 导出 / 策略管理三个弹窗 |
| `src/pages/policy_groups/view.rs` | 策略视图页签的头部增加按钮 |
| `src/app.rs` | 导入、导出、保存当前配置、应用配置的动作 |

## 风险

- 应用配置会替换现有的路由规则、策略组和出口分组，所以应用前得先能「保存当前配置」。
- 节点成员按名字迁移，名字重复时取第一个。
- 规则里的 geo 集合（如 `GEOSITE,youtube`）能不能用，取决于本机的 geo 数据，应用后由内核校验。
