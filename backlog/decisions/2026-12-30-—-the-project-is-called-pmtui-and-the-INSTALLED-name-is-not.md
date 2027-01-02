---
id: decision-293
title: 2026-12-30 — the project is called pmtui, and the INSTALLED name is not
date: '2027-01-02T10:59:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** every place a person reads the project's name says `pmtui` — the three document titles,
`AGENTS.md`, `docs/SPEC.md`'s opening prose, both shipped skills, the crate doc, `pmtui --help`'s
banner and the installer's own banner and uninstall text. `install.sh`'s `APP` stays
`agent-manager`, with a comment at the assignment saying why.

**Evidence:** the repository has been `hung-phan/pmtui` for some time — `install.sh` already reads
`REPO="hung-phan/pmtui"` — while 160 files still said `agent-manager`. Sorting them showed the name
is four different things, and only one of them is prose:

- PROSE: titles, descriptions, help text. Renamed.
- THE CRATE: `Cargo.toml`'s `name` plus 1350 `use agent_manager::` sites. Not renamed — the diff is
  1350 lines for no runtime effect, and the binaries a person types are already `pmd` and `pmtui`.
- THE RUNTIME PATHS: `$XDG_RUNTIME_DIR/agent-manager/` and `~/.cache/agent-manager/{locks,ssh}`
  (`src/lease.rs`, `src/remote/host.rs`). Not renamed.
- THE RELEASE ASSET: `${APP}_${ver}_${OS}_${ARCH}.tar.gz`. Not renamed.

**Alternative rejected:** renaming `APP` too, which is what a text replace would do. Two measured
reasons it is a one-way door. An installed copy SELF-UPDATES by fetching that exact asset name, so a
rename makes every already-installed version look for a file no release publishes — and they stop
updating with no error to show for it. And the dashboard's single-instance lock lives under those
directories, so a build on the new path cannot see the lock held by one still on the old path, which
is two dashboards on one `(registry, socket)` — the thing
[Ownership and writes](DESIGN.md#1-ownership-and-writes) exists to prevent. Doing it properly needs a
release that publishes BOTH asset names and reads BOTH path roots, then a later one that drops the
old; that is a row in `docs/review-backlog.md`, not an edit.

**Consequence:** `docs/decisions.md`, `docs/progress.md` and `docs/superpowers/specs/` were left
alone on purpose. Both journals are APPEND-ONLY — "the text of a landed entry is not edited to say
something different" — and the specs are dated write-ups of what was designed then. `README.md` and
`docs/DESIGN.md` also keep `agent-manager-*` where they name folders OLDER RELEASES ACTUALLY WROTE,
and `docs/GUIDE.md` keeps the real cache paths. Renaming any of those would make a true sentence
false.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

