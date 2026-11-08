# Changelog

All notable project changes are documented here. Commits made by an agent add
an entry under `Unreleased` and carry the `Co-Authored-By: Claude Code` commit
trailer.

## Unreleased

- Keep the application running in the menu bar (macOS) and the system tray
  (Windows) when the main window is closed: the window can be opened again from
  the icon, and only the "退出" item of its menu really quits the application.
- On macOS, take the Dock icon out together with the main window and bring it
  back when the window opens again, so the application behaves like a menu bar
  tool while no window is open.
- Redraw the node cards in the layout of Clash Verge: the name and the latency
  on the first line, the protocol and the UDP/XUDP tags on the second; an exit
  group shows the node it currently points at together with its type.
- Let the exit groups inside a policy group share one grid with the nodes, and
  give DIRECT and REJECT the same card, leaving out the information they do not
  have.
- Initialize the Git repository with ignore rules for build output and runtime
  data, normalized text files, and identifiable agent commits that follow
  `<type>(<scope>): <subject>` and update this changelog.
- Record the plan for the repository setup and the commit conventions in
  `docs/plans/git-repo-and-commit-conventions.md`.
