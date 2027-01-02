---
id: TASK-2
title: 2026-12-04 — Fixed the macOS orphan-tmux-client bug
status: Done
assignee: []
created_date: '2027-01-02T10:53:52Z'
labels:
  - journal
dependencies: []
ordinal: 2000
workflow_history:
  - at: '2027-01-02T10:53:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — New `src/tmux/orphan_client.rs`. Client counting now counts only clients whose
spawning process is still alive. The fix is in the READ, so all 8 `has_clients` callers are
corrected at once — no reaper process, no detach side effect.

**Why** — `arm_parent_death` (`src/tmux/real.rs`) uses `PR_SET_PDEATHSIG`, which is Linux-only. On
darwin a SIGKILLed pmtui left its `tmux attach` child holding a client forever. Every `has_clients`
reader then saw a human who was gone: pmd deferred every tick and `s` refused, both silently. The
measured symptom was a live row parked 47 hours past its cadence.

**Why in the read** — a reaper is a second process with authority over clients, and a detach is a
side effect that can land on a human who IS there. A count that ignores dead spawners is neither.

**Evidence** — Measured three levels deep with the pty held outside the dying parent, on both
platforms. An ssh DROP closes the tty and releases the orphan on both, so only a crash with the
terminal still alive strands a client. On macOS the client persisted and `ps -o ppid=` read 1.
Integration failure set identical to HEAD: 13 failures on both sides, diffed.

**Follow-ups** — `arm_parent_death` is left as-is on Linux; the read-side fix makes it belt and
braces rather than the mechanism.

---
<!-- SECTION:FINAL_SUMMARY:END -->
