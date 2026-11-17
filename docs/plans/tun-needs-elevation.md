# TUN 需要提权：装一个系统记住的服务

## 规划

**目标**

内核开着 TUN 的时候报 `Start TUN listening error: configure tun interface: Connect:
operation not permitted` ✗ —— 建 TUN 网卡要管理员权限 ✓。所以 ✓：程序起内核的时候要提权 ✓，
而且**系统要记住这次提权** ✓（以后重启内核不用再输密码 ✓）。

**验收标准**

1. 内核的配置里 `tun.enable` 是真的时候 ✓，程序知道内核需要管理员权限 ✓。
2. 第一次遇到这种情况 ✓，程序装一个系统服务 ✓（launchd 的守护进程 ✓），装的时候 macOS 问一次
   管理员密码 ✓ —— **系统记住了** ✓（服务一直在 ✓）。
3. 之后启动、停止、重启内核都走这个服务 ✓（内核以 root 跑 ✓）→ TUN 能建起来 ✓。
4. 服务不在的时候 ✓，程序照旧用自己的方式起内核 ✓（没有 TUN 的时候 ✓）。
5. 服务坏了或者没起来 ✓，程序说清楚原因 ✓，不静默地失败 ✓。

**影响范围**

- `src/features/core_service/mod.rs`（新）：要不要提权 ✓、服务在不在 ✓、说话 ✓、装服务 ✓。
- `src/features/core_service/service.rs`（新）：服务自己 ✓（套接字 ✓、命令 ✓）。
- `src/main.rs`：`--core-service` ✓（服务模式 ✓）。
- `src/app.rs`：起内核 ✓、停内核 ✓ 走服务 ✓。
- `src/features/logging/mod.rs`：服务里也能写内核的日志 ✓。
- 页面 ID、区域 ID 没改 ✓。

**后来补的两处**

- **套接字留着 ✗**：服务被杀之后会留下套接字文件 ✓，程序以前只看文件在不在 ✓ → 以为服务还在 ✓
  → 不装服务 ✓ → 连过去被拒绝 ✓。现在要真的连上才算服务在 ✓。
- **TUN 设备留着 ✗**：内核被强杀之后 TUN 设备会留在那里 ✓ → 下一个内核用它 ✗ →
  `resource busy` ✓。程序现在看看设备名有没有被占 ✓，占了就换一个空着的 ✓。

**风险**

- 服务是 root 跑的 ✓ → 它的套接字谁都能连 ✗ → 只能下「起/停/重启」三种命令 ✓（不能执行
  别的 ✓）✓，套接字放在程序自己的数据目录里 ✓。
- 装服务要管理员密码 ✓ → macOS 的授权框 ✓ → 输一次 ✓ → 系统记住 ✓（服务常驻 ✓）。
- 用户不想留服务 ✗ → 可以自己删掉那个 plist ✓（文档里写清楚 ✓）。

**回退**

不用服务 ✓（`core_service` 不被调用 ✓）→ 内核还是以用户的身份跑 ✓ → TUN 还是不行 ✓（但
其它什么都不变 ✓）。

## 设计

见 `docs/designs/tun-needs-elevation.md` ✓。

## 编码

1. 判断内核要不要提权 ✓。
2. 装服务 ✓（macOS 的授权框 ✓）。
3. 服务：套接字 ✓ + 起/停/重启 ✓。
4. 程序：起内核、停内核走服务 ✓。

## 测试

- 单元测试：配置里开着 TUN 就要提权 ✓、关着就不要 ✓；服务的话 ✓；套接字路径 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：装服务 ✓（输密码 ✓）→ 内核以 root 跑 ✓ → TUN 建起来 ✓（日志里没有那个错 ✓）。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓（内核管理页多一句说明 ✓）
- `docs/plans/tun-needs-elevation.md`、`docs/designs/tun-needs-elevation.md` ✓
