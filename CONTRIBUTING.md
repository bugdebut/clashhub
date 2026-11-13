# Contributing

1. Read `AGENTS.md` and the relevant docs under `docs/`.
2. Keep changes scoped and add tests.
3. Verify the change:

   ```bash
   cargo fmt --check
   cargo check
   cargo test
   cargo clippy --all-targets --all-features -- -D warnings
   ```

4. Update `docs/ui-map.md` when a page or a shell region changes.
5. Do not claim a test passed unless it was executed.

## Commits

- Commits are made as the agent identity `agent <agent@localhost>`. The
  repository-local Git configuration sets it, so a commit picks it up
  automatically; in a fresh clone run
  `git config user.name agent && git config user.email agent@localhost`.
- Human commits may use any clear subject and do not need an agent marker.
- Agent commits must use `<type>(<scope>): <subject>`, update `CHANGELOG.md`
  under `Unreleased`, and carry the commit trailer
  `Co-Authored-By: Claude Code <noreply@anthropic.com>`.
- The repository's `commit-msg` hook checks the formatting and the staged
  changelog for commits carrying the agent trailer. Commits without the trailer
  are treated as non-agent commits.
- Supported types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`,
  `build`, `ci`, `chore`, `revert`, and `deps`.
- The scope is the lowercase name of the module the change belongs to, for
  example `nodes`, `policy-groups`, `docs`, or `build`.
- Example:

  ```text
  feat(nodes): 节点卡片显示协议与 UDP 能力

  Co-Authored-By: Claude Code <noreply@anthropic.com>
  ```

The hook is enabled by repository-local Git configuration
(`core.hooksPath=.githooks`); run `git config core.hooksPath .githooks` if hooks
are disabled in a fresh clone.
