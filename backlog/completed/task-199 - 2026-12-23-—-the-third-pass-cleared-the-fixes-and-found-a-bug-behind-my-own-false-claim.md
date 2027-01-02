---
id: TASK-199
title: >-
  2026-12-23 — the third pass cleared the fixes and found a bug behind my own
  false claim
status: Done
assignee: []
created_date: '2027-01-02T11:04:18Z'
labels:
  - journal
dependencies: []
ordinal: 199000
workflow_history:
  - at: '2027-01-02T11:04:19Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui-codex` verified the two things I could not check myself. My tmux absence
wording is correct for this code path, traced to upstream 3.6a `cmd-find.c:1085/:1227/:983`,
`cmd-queue.c:891-892` and `file.c:278`: stderr, newline-terminated, no prefix or suffix for an
ordinary unattached non-control client. The three manual-removal fixes hold and the no-socket guard
is correctly scoped, so chat removal still works.

**And my claim that both `endpoint_of` wrappers are safe on a read error was false.**
`launch_endpoint` is safe. `row_endpoint` also feeds SPAWN RECOVERY, which writes: `Unknown`
serializes as an empty socket and `write_receipt` replaces the file, so for a legacy row whose
receipt is its only placement evidence, a failed lookup could put an empty socket over the one
record of where the child runs. `precheck` now resolves through `try_launch_endpoint` with the
registry it already holds — which removes the redundant reload outright — and holds the phase on a
failed receipt read.

**What it cost** — about 20 lines, one new fallible wrapper, and a redundant registry load removed.

**WHAT THE TEST DOES NOT PROVE.** Mutation-testing shows the new regression does NOT pin the hold:
reverting it leaves the test green, because the frame-level disposition check holds an unreadable
receipt before `precheck` looks anything up. Both failure modes the hold closes are races a
single-threaded test cannot stage. The hold is correct by construction; the test guards the outcome.
That is written into the test's own comment and its decision entry, because the comment I first wrote
claimed more than mutation supported — **the third test this session that looked like coverage it did
not have, and the first two were caught by review rather than by me.**

**Follow-ups** — codex also noted cancel resolves an endpoint at `spawn_harvest.rs:378` and looks it
up twice more at `:530` and `:1061` to write receipts; neither second lookup licenses a kill, so this
is redundancy rather than a defect, and passing the first value through is the tidy-up. Not done.

---
<!-- SECTION:FINAL_SUMMARY:END -->
