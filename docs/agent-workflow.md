# Agent workflow contract

The workflow is a quality gate, not just a suggested order.

## 1. 规划

Output:
- Goal and non-goals
- Acceptance criteria
- Region IDs and modules affected
- Risks and assumptions
- Validation commands

Do not start broad implementation while acceptance criteria are unclear.

## 2. 设计

Output:
- UI behavior and states
- Module ownership and public interfaces
- State/data flow
- Error and empty states
- Test plan

For a UI task, consult `docs/ui-map.md` and GPUI Kit Design Guides.

## 3. 编码

- Change only the planned modules unless new evidence requires a plan update.
- Prefer existing GPUI Kit components.
- Keep state transitions explicit.
- Add behavior tests alongside the implementation where feasible.

## 4. 测试

Suggested gate sequence — the script of the platform runs all four checks and prints the exit code of each one:

```bash
scripts/check.sh          # macOS and Linux
pwsh -NoProfile -File scripts\check.ps1          # Windows
```

The four checks are `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓
and `cargo clippy --all-targets --all-features -- -D warnings` ✓.

Record:
- Exact command
- Exit status
- Relevant output
- Any platform or dependency limitation

A test that was not run is `未运行`, not `通过`.

## 5. 文档

Update the relevant subset:
- `README.md`
- `docs/architecture.md`
- `docs/ui-map.md`
- `docs/plans/`
- `docs/designs/`
- `docs/decisions/`

## Final report

```text
规划：...
设计：...
编码：...
测试：命令及真实结果
文档：...
风险/后续：...
```

## Technology-stack changes

When a task introduces, upgrades, replaces, or removes a significant technology, apply the specialized gate in `docs/technology/README.md` and use `docs/technology/technology-change-checklist.md`. The ordinary five stages still apply; the technology workflow adds explicit comparison, compatibility, license/security, dependency-boundary, and rollback checks.

## Toolchain preflight

Before compiling or testing, read the root `rust-toolchain.toml` and run `rustup show active-toolchain`. If the configured toolchain is missing or cannot be installed, report that as an environment blocker instead of silently selecting another version. Toolchain changes must follow `docs/technology/README.md` and its checklist.
