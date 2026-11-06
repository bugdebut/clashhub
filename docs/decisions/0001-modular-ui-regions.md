# ADR 0001: Named UI regions

- Status: Accepted
- Date: 2026-10-27

## Context

AI-assisted changes become unreliable when UI areas have informal names and a single large view owns the whole interface.

## Decision

Give each top-level UI region a stable ID, Chinese name, aliases, source file, responsibilities, and test expectations. Maintain the registry in `docs/ui-map.md`.

## Consequences

- Natural-language requests can resolve to a predictable source module.
- Region IDs and the map must be updated when the UI structure changes.
- Cross-region changes must list all affected regions in the plan.
