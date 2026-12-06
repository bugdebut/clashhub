# 系统代理：PAC 模式修好，固定地址与 PAC 不再同时生效

## 规划

**目标**

修好 Windows 上系统代理的四处问题，让守卫和设置页看到的状态与系统一致。

**根因（实测，2026-12-06）**

1. `windows::matches` 在 PAC 模式下查的是 `ProxyEnable` 的值，却在输出里找 `AutoConfigURL`
   这个名字——永远找不到，开着 PAC 时一律判成「不匹配」，守卫每个间隔都重写一遍。
2. 写进 `AutoConfigURL` 的是 `file://C:\Users\…\proxy.pac`，不是合法的文件地址
   （应为 `file:///C:/Users/…/proxy.pac`）。
3. 固定地址和 PAC 是同一件事的两种说法，却能同时生效。
4. PAC 模式不看 `enabled`：关掉系统代理后 `AutoConfigURL` 还留着，系统继续走 PAC。

**不做的事**

- 不改 macOS 和 Linux 的实现。
- 不把系统代理和 TUN 设成互斥：两者可以共存，程序里本来就没有这类限制，这次也不引入。
- 关掉系统代理时不动别的程序的 PAC 文件。

**验收标准**

1. 四种状态（固定开、PAC 开、PAC 关、固定关）下 `matches` 都为真。
2. 固定开时没有 PAC，PAC 开时固定代理是关的。
3. 关闭时（PAC 模式）`AutoConfigURL` 被删掉。
4. 四道门禁通过。

## 设计

- 父模块加两个纯函数，`apply` 与 `matches` 都从它们来：
  - `pac_file_url(path)`：`file:///C:/dir/proxy.pac`（三个斜杠、正斜杠）。
  - `is_what_is_wanted(enabled, pac_mode, address, pac_url, current)`：系统的设置是不是程序想要的。
    开着时固定与 PAC 只有一种生效；关掉时要求 `ProxyEnable=0`，PAC 模式还要求没有
    `AutoConfigURL`，固定模式则不管别的程序的 PAC。
- `InternetSettings` 结构体描述读回来的四个值。
- `mod windows`：`query` / `read` / `set` / `remove` 四个小函数包住 `reg`；`apply` 按上面的规则写，
  `matches` 读回来交给 `is_what_is_wanted`。

## 结果（2026-12-06，Windows x86_64）

- 新增单测 4 个，先确认失败再实现：`the_pac_file_is_addressed_the_way_the_system_reads_it`、
  `the_fixed_address_is_what_is_wanted_when_it_is_on`、
  `the_pac_file_is_what_is_wanted_when_it_is_on`、
  `nothing_of_the_program_is_wanted_when_it_is_off`——全部通过（系统代理共 9 个测试）。
- 真实注册表上的临时探测（跑完已从源码里移除）：固定开 `ProxyEnable=0x1`、无 PAC、`matches` 为真；
  PAC 开 `ProxyEnable=0x0`、`AutoConfigURL=file:///C:/Users/canto/AppData/Roaming/clashhub/proxy.pac`、
  `matches` 为真；PAC 关 `AutoConfigURL` 被删、`matches` 为真；固定关 `matches` 为真；
  测试后注册表恢复原样。
- 门禁：见提交时的记录。
- 未验证：浏览器在 PAC 模式下是否真的按 `file:///` 地址读到了文件（要人工看一次）。
