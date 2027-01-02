---
id: TASK-284
title: >-
  2027-01-01 — an alias to the registry was a second broker, and a second
  request directory
status: Done
assignee: []
created_date: '2027-01-02T11:05:45Z'
labels:
  - journal
dependencies: []
ordinal: 284000
workflow_history:
  - at: '2027-01-02T11:05:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A confirmed review-backlog row, and the Mac session's review of the fix found two more things than
the row did. `Registry::load` follows a file symlink and every registry-derived path is a suffix or
a hash of the registry's path, so two processes naming one registry through different spellings took
different broker leases and both brokered, each watching its own `<registry>.scheduler`. Worse, a
SAVE through an alias replaced the link with a regular file, splitting one fleet into two registries
that then diverged in silence — on every build before this one.

`lease::canonical_registry` now resolves inside the derivation, for the sibling paths, the write
lock and the save. The HASHED names keep the literal spelling on purpose: resolving one renames it,
so a new build would not see the singleton a running old pmd holds, measured on macOS and true on
this devbox too. Two doc comments that claimed this already held are corrected, and one paragraph of
the decision entry that claimed there was no upgrade window is corrected with the measurement that
refuted it. Every new test fails with its own fix neutralised.
→ `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
<!-- SECTION:FINAL_SUMMARY:END -->
