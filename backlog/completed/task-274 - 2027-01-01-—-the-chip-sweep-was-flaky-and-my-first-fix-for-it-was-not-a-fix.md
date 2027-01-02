---
id: TASK-274
title: 2027-01-01 — the chip sweep was flaky, and my first fix for it was not a fix
status: Done
assignee: []
created_date: '2027-01-02T11:05:35Z'
labels:
  - journal
dependencies: []
ordinal: 274000
workflow_history:
  - at: '2027-01-02T11:05:36Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
I shipped the all-themes chip test in #301 with "race-proof" in its own doc comment. It is not.
`apply` is process-wide and the two all-themes sweeps run in parallel, so any SEQUENCE of global
reads can straddle the other's switch.

First fix split the pure rule out and read the backgrounds into locals. Still wrong: the HUES are
global reads too, a moment later, so the comparison mixed one theme's hue with another's background.
Caught with logs kept this time — `catppuccin-frappe` computing "clears" from 1.59:1 and 1.15:1,
3 failures in 25 runs.

Real fix: the sweep reads nothing through the global. Each theme is loaded and its colours taken off
the instance. 0 failures in 25 runs by the same protocol. It also stops the sweep perturbing every
other test that reads a colour, which it had been doing all along.

I deleted the first batch of logs mid-hunt and lost the one failure they held — the exact mistake
the version-probe backlog row exists to warn about, made while fixing something else.
→ `docs/decisions.md`, "a theme sweep must read nothing through the global it is sweeping".
<!-- SECTION:FINAL_SUMMARY:END -->
