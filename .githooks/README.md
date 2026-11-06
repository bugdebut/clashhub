# Git hooks

The hooks in this directory are versioned, so every clone gets the same ones.

They are not active by default. Turn them on once per clone:

```bash
git config core.hooksPath .githooks
```

## commit-msg

Checks a commit that carries an agent trailer — `Co-Authored-By: Claude Code`
or `Agent: Codex`. Such a commit must have a `<type>(<scope>): <subject>`
subject and must stage a `CHANGELOG.md` update.

Commits without the trailer are not checked, so a commit written by a person is
never blocked by it.
