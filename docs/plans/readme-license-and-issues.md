# README 重写、AGPL v3、issue 模板与策略导入导出实测

## 规划

**目标**

1. 把 README 从「英文、给开发者看的长文」改成「人话」：一句话说清它是什么、装哪个、怎么用、数据在哪、出问题去哪说。
2. README 顶部加图标（仓库里现成的猫头 `src/icon/web/cat-256.png`）与徽章。
3. 项目改用 **AGPL v3**：`LICENSE`、`Cargo.toml` 的 `license`、README 的许可证一节、ADR。
4. 建三种 issue 模板：BUG 反馈、功能建议、策略分享。
5. 实测「分流策略 → 策略视图 → 策略管理」的**导出 / 导入**能不能正常跑。

**现状**

- `README.md` 是英文长文（约 38 KB），把功能细节、构建、门禁、架构、提交规范混在一起；
  新来的人读完还是不知道「这软件是干什么的」。
- 仓库**没有** `LICENSE`，`Cargo.toml` 没有 `license` 字段 → 按法律算「保留所有权利」，
  别人不能合法编译或分发。
- `.github/` 只有 `pull_request_template.md` 与三个 workflow，**没有 issue 模板**。
- 策略导入导出：`policy_presets` 已有 `capture` / `to_yaml` / `from_yaml` / `apply_to_store`，
  以及单测 `a_configuration_survives_the_round_trip_through_a_file`；缺的是**在真机上走一遍界面**。

**做法**

- README 用中文重写成短文：图标 + 徽章 + 一句话 + 装哪个 + 第一次打开 + 页面清单 + 常见操作 + 数据目录 +
  出问题去哪 + 自己编译 + 许可证；旧英文全文搬到 `docs/features-detail.md` 留档，README 里给链接，
  **信息不丢**。
- `LICENSE` 放 FSF 的 AGPL v3 原文（不改字），`Cargo.toml` 写 `license = "AGPL-3.0-only"`，
  ADR `0046-agpl-3-license.md` 记下为什么是 AGPL v3、为什么不是 MIT/GPL/或更新版本。
- 模板用 GitHub 的 issue forms（`.github/ISSUE_TEMPLATE/*.yml`）与 `config.yml`：
  三种模板各自带必填项，空白 issue 关掉。
- 导入导出：先跑既有单测，再在**真机界面**上导出到默认路径、读文件、导入回程序、
  确认「分流策略管理」里多出这条，最后删掉它，把机器恢复原样。

**验收标准**

1. README 打开第一屏能看懂「这是什么、装哪个、下一步点哪里」，顶部有图标与徽章。
2. `LICENSE` 是 AGPL v3 全文；`Cargo.toml` 的 `license` 与之一致；README 有许可证一节。
3. 新建 issue 时有三种模板可选，必填项清楚；空白 issue 关闭。
4. 导出得到一个能读回来的 YAML；导入之后出现在策略管理列表里；删除后回到原状。
5. 门禁四项通过（`scripts/check.ps1`）。

**风险**

- 导入会写进程序数据目录里的策略列表；实测完要删掉，否则用户多一条「测试」策略。
- 导出默认写到 `DEFAULT_PATH`（程序算出来的路径），实测会真的落一个文件；记下路径，测完删除。
- 许可证是法律文件，`LICENSE` 必须与 FSF 原文逐字一致，**不能手写**。
