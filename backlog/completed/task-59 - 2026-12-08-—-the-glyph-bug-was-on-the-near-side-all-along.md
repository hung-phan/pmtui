---
id: TASK-59
title: 2026-12-08 — the glyph bug was on the near side all along
status: Done
assignee: []
created_date: '2027-01-02T11:01:57Z'
labels:
  - journal
dependencies: []
ordinal: 59000
workflow_history:
  - at: '2027-01-02T11:01:58Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/display.rs`: `status_category` gets its own `v.host.is_some()`
arm above the tier arm, so a far row's glyph follows its host's `working` whatever its tier.
`src/tmux/send_gate.rs`: new `pane_is_executing`, which `run_list` now calls instead of the send
gate's `classify_pane_styled`, so a dialog and a human's unsent draft stop counting as work. Five
tests.

**Why** — the human reported the glyph a SECOND time after v0.3.8 shipped the far-side fix. They
were right again, and the cause was somewhere I had not looked: their row carries no `tier` (its
far state directory holds only `outbox` — no `config.json`), and the "a remote row is running only
if its host says so" rule lived INSIDE the `tier == Some(Standard)` arm. So the row matched no arm
that reads the pane and fell to the final `else`: idle for ever. The far listing had been correct
the whole time. The second fix is the last of the four false greens review had found.

**Evidence** — proved A/B in a real dashboard, not only in tests. `RemoteHost.ssh_bin` is
configurable, so an ssh stand-in ran the far command locally against a scratch registry and tmux
socket, giving a far row of exactly the reported shape (`tier` absent, `fresh`, live) but
`working: true`. Released v0.3.8 drew `○ busybot` under `○ 1 idle`; the fixed build drew
`● busybot` under `● 1 running`. Plus: `cargo fmt`, `cargo clippy -D warnings`, the full suite
(1299 + 38 + 1461 + 16, rc=0), and the coverage gate on the devbox oracle — every production file
at or above 95% for regions, functions and lines. The human's own fleet was read ONLY read-only;
every scratch server and file was torn down.

**Then a review found a defect in EACH fix, and both were regressions of the same kind the fixes
were meant to stop.** The glyph arm had no `!pmd_drives_row` conjunct, so a far AUTOPILOT row went
idle whenever its host answered `working: null` — the whole first nudged turn of every session,
since the hook appends on turn completion — contradicting the local answer for the same state that
`tests/chrome.rs` pins as running. And `pane_is_executing` excluded a draft in the box, which calls
a STREAMING claude not-working, because claude keeps its composer up and queues typed input all
turn; the exclusion bought nothing either, since a drafted box is already a prompt row. Both fixed,
both pinned by a test proved to fail on revert. I had recorded the autopilot change as a deliberate
improvement in the first version of this entry; it was not, and `docs/decisions.md` now says so.

**Follow-ups** — this fix is in the DASHBOARD, so the laptop is the side that needs the next
release, not the devbox. NOT verified on real hardware: the review's two remaining caveats, that a
dialog hashes its whole capture (footer included) for the 400 ms recheck because it has no prompt
row, and that a draft wrapping to a second line shifts the bottom-anchored transcript — both report
`working: true`, both strictly better than the unconditional `Some(true)` they replace. Still open:
how a session comes to exist with no `config.json` at all, a claude feedback survey reading as work
(pre-existing), and the unbounded frame count in `consume_serve_lines`.

---
<!-- SECTION:FINAL_SUMMARY:END -->
