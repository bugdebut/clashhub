# Changelog

All notable project changes are documented here. Commits made by an agent add
an entry under `Unreleased` and carry the `Co-Authored-By: Claude Code` commit
trailer.

## Unreleased

- Redraw the node cards in the layout of Clash Verge: the name and the latency
  on the first line, the protocol and the UDP/XUDP tags on the second; an exit
  group shows the node it currently points at together with its type.
- Let the exit groups inside a policy group share one grid with the nodes, and
  give DIRECT and REJECT the same card, leaving out the information they do not
  have.
- Format the sources with rustfmt, so `cargo fmt --check` passes.
