---
id: TASK-198
title: >-
  2026-12-23 — the re-review found two blockers in the fixes, one hidden by my
  own test
status: Done
assignee: []
created_date: '2027-01-02T11:04:17Z'
labels:
  - journal
dependencies: []
ordinal: 198000
workflow_history:
  - at: '2027-01-02T11:04:18Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui-codex` reviewed the FIVE FIXES from the round below, its own findings
being the spec for them. It confirmed 2 and 5 correct, and found two blockers plus a residual hole.
All three are fixed.

1. **The receipt was read TWICE.** My fix added a `receipt_lookup_failed` predicate and left
   `endpoint_of` to read again. A valid FOREIGN receipt on read one and an I/O error on read two
   answer "the read was fine" then "nothing names a server" — which admits a local vouch over a
   record naming somewhere else, the exact outcome the fix existed to prevent. **And my test could
   not see it**, because it kept the receipt bad throughout and so only ever exercised read one. I
   had asked codex specifically whether any fix was pinned only by a test sharing my assumption;
   this was one. `try_endpoint_of` now returns `Result<Endpoint>` from ONE read.
2. **The absence diagnostics were matched as substrings.** A kill of `pm-live` accepted an absence
   reported for `pm-live-old`, because one name is a prefix of the other, and any text merely
   mentioning `no current target` counted — including in a SUCCESS response that never printed
   `KILLED`. Codex checked upstream 3.6a `cmd-find.c` and measured both wordings on a private
   server. Whole lines now, and only on an unsuccessful status. My earlier wrong-name control could
   not catch the prefix case because its names did not overlap.
3. **The no-socket fix closed half its hole.** The attestation does now run for a socket-less driver
   whose row records an identity — but with neither a socket nor a `launch.server`, a row that NAMES
   an endpoint still got an unbound kill having passed nothing. That refuses now.

**What it cost** — five more tests, each mutation-verified. One of them pins the half the two-read
bug would have broken: a receipt that reads fine and names another server must beat a vouch.

**What this round is really about** — two consecutive reviews each found real defects in the fix
written for the previous review's findings. Every gate was green before each of them, including
coverage and the real-tmux suite. The gates test what I thought to test, which is the same blind
spot twice over; the review is what found the assumption itself.

---
<!-- SECTION:FINAL_SUMMARY:END -->
