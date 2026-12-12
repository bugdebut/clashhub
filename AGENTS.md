# Agent contract

This file is the authoritative working agreement for AI coding agents in this repository.

## Project Rust toolchain

- Treat the root `rust-toolchain.toml` as the authoritative toolchain configuration.
- At the start of build/test work, check `rustup show active-toolchain` and report toolchain installation or override problems explicitly.
- Do not silently change the toolchain channel or pin a version to make a failing build appear to pass. Verify GPUI Kit compatibility first.
- If the toolchain configuration changes, update `docs/technology/stack.md`, follow the technology-change checklist, and record the reason and validation in `docs/decisions/`.

## Required task lifecycle

For every non-trivial request, complete these phases in order:

1. **规划**: restate goal, acceptance criteria, affected page/region IDs, modules, tests, and risks. Save `docs/plans/<short-task-name>.md`.
2. **设计**: decide component boundaries, state ownership, page navigation, data flow, error/empty states, and test strategy. Save/update `docs/designs/<short-task-name>.md` for UI or architectural changes.
3. **编码**: implement the smallest coherent change in the owning module.
4. **测试**: run the gate script of the platform — `scripts/check.ps1` on Windows, `scripts/check.sh` on macOS and Linux. It runs `cargo fmt --check`, `cargo check --all-targets`, `cargo test` and `cargo clippy --all-targets --all-features -- -D warnings`, and prints the exit code of every check. Report the real exit codes; a check that did not run is `未运行`.
5. **文档**: update README, architecture, `docs/ui-map.md`, and `ui-regions.json` when affected.

Tiny typo-only changes may keep phases brief, but all five phases must be considered.


## Introducing or changing a technology stack

Before adding, replacing, removing, or materially upgrading a framework, runtime, database, UI library, build tool, or test tool, follow `docs/technology/README.md` and complete `docs/technology/technology-change-checklist.md`.

- Update `docs/technology/stack.md` with purpose, version policy, allowed scope, official docs, alternatives, risks, validation, and rollback.
- Record architectural trade-offs in `docs/decisions/` and implementation steps in `docs/plans/`.
- Update architecture, workflow, README, and UI region maps only when their responsibilities or instructions are affected.
- Do not begin implementation until the problem, acceptance criteria, boundaries, and validation plan are clear.
- Never claim validation passed unless the command actually ran; mark skipped checks as not run with a reason.

## UI terminology is an API

Before editing UI, resolve the user's phrase in `docs/ui-map.md`:
- Shell region: `shell.*`, source under `src/ui/`
- Page: `page.*`, source under `src/pages/`

If a request changes both navigation and page content, list both IDs in the plan. If ambiguous, ask one concise clarification rather than guessing.

## Multi-page architecture rules

- `src/main.rs` only bootstraps the app.
- `src/app.rs` owns app-level navigation state.
- `src/ui/shell.rs` composes shell regions; no feature business logic.
- `src/ui/workspace.rs` is a page host only. Never implement page-specific content there.
- `src/pages/mod.rs` is the page registry/dispatcher, not a dumping ground for page UI.
- Every page has a stable ID and dedicated module. Complex pages should grow into a directory with local components/state/tests.
- Shared business logic belongs in `src/features/<feature>/` or domain modules, not duplicated across pages.
- Keep page modules independent; avoid circular dependencies and hidden global state.
- Do not rename page IDs or region IDs casually. Update registry, tests, docs, and migration notes together.

## Coding rules

- Read GPUI Kit docs/examples for unfamiliar APIs; never invent framework APIs.
- Prefer documented GPUI Kit components before custom controls.
- Make small, reviewable changes; avoid unrelated refactors.
- No placeholder implementation presented as finished functionality.
- Never claim tests/build/manual checks passed unless actually run.
- Do not swallow errors without a diagnostic path.

## Commit conventions

- A commit made by an agent must use the subject `<type>(<scope>): <subject>`, for example `feat(nodes): 节点卡片显示协议与 UDP 能力`.
- Commits are made as the identity `agent <agent@localhost>`; the repository-local Git configuration sets it (`git config user.name agent && git config user.email agent@localhost`).
- The type is one of `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`, `deps`. The scope is the lowercase name of the module the change belongs to.
- The subject says in one line what changed, in the language of the changed text, without a trailing period.
- Every agent commit adds a line to the `Unreleased` section of `CHANGELOG.md` and ends with the trailer `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- The trailer is what marks a commit as an agent commit: the `commit-msg` hook checks the subject format and the staged changelog only for commits that carry it, so commits written by a person are never blocked.
- The hook lives in `.githooks/` and is enabled by `git config core.hooksPath .githooks`; run that command in a fresh clone.

## Completion report

- **规划**: criteria and affected IDs
- **设计**: module/state decisions
- **编码**: files changed
- **测试**: exact commands and actual results
- **文档**: updated docs
- **风险/后续**: unresolved issues
