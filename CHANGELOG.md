# Changelog

All notable project changes are documented here. Commits made by an agent add
an entry under `Unreleased` and carry the `Co-Authored-By: Claude Code` commit
trailer.

## Unreleased

- Show the icons that were missing: the program registered only the default
  icon bundle of GPUI Kit, so every icon outside it — the crossed out refresh
  of a subscription that keeps out of the automatic update, and the icons of
  首页 / 订阅 / 分流策略 / 调试 in the sidebar — was never drawn. The bundle is
  a super set of the icons the program names, so the extra ones are embedded
  by hand now, and a test reads the icon names out of the source and checks
  that every one of them can be loaded.
- Split the log page into two tabs: 程序日志 shows the log file of the program
  and the files that were rotated away, 内核日志 shows the live log of the core.
  Each tab is refreshed on its own.
- Read the log of the core over its WebSocket interface (`GET /logs`) instead
  of its log file, so the lines arrive while they happen; the collection can be
  paused and resumed, and the connection is made again when the core drops it.
- Fill the log of the core with the lines that came before the connection, so
  a restarted core does not leave the page empty: the core does not send its
  log to a new subscriber, so the lines are taken from its log file.
- Show the logs the other way round, with the newest line on top.
- Use `clash.mate` as the User-Agent of a new subscription; it can be changed
  in the add bar and in the edit dialog, and every subscription keeps its own.
- Let a subscription keep out of the automatic update on its own: the edit
  dialog has an 自动更新 switch, a subscription that has turned it off shows a
  crossed out refresh icon after its name on its card, and it is left alone
  even while the program-wide 定期更新订阅 switch is on. The icon is drawn in
  the secondary text colour of the theme, which is the only one of them that
  every colour scheme keeps readable.
- Update the subscriptions that are due on their own, following the program-wide
  定期更新订阅 switch and the update interval; the worker was configured but
  never run before.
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
