---
id: TASK-33
title: >-
  2026-12-07 — Every remote row now knows whether its pane exists, and review
  deleted my design
status: Done
assignee: []
created_date: '2027-01-02T11:01:31Z'
labels:
  - journal
dependencies: []
ordinal: 33000
workflow_history:
  - at: '2027-01-02T11:01:32Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — each poll makes two ssh calls over the one held master: the listing, and
`tmux -L <socket> list-sessions`. `HostSnapshot::panes` holds the set, `App::refresh` writes it onto
each remote row's `session_live`, and `render::terminal_known_gone` is `!v.session_live` for a remote
row too. `remote_view` seeds that field `true` instead of copying the wire's `live`.

**Why** — closing the gap recorded when the "terminal offline" fix landed: the preview's capture was
the only honest answer about a remote pane and a preview is drawn for the SELECTED row only, so an
unselected remote row whose pane had died sat on "loading from the host…" indefinitely.

**Evidence** — verified live: `prototypes` draws `needs you`, and `gpubox` — paused, no pane — now
reads "no agent running there — press Enter to resume it" instead of "loading". Two guards were
each checked by reverting them in production and watching the test fail.

**My first design was one round trip, and review found it cost three defects, none visible to a
green suite.** Appending the pane query to the listing behind a printed marker meant: a compound
remote line, which needs a POSIX shell — and `shq`'s escaping is itself csh-incompatible, so `sh -c`
does not rescue it and a tcsh host answered `Unmatched` and lost EVERY row (reproduced against
`/bin/tcsh`); the exit status of `a; b && { c; }` is the GROUP's, so a host with no `pmtui` exited 0
and its `command not found` was discarded; and a protocol separator sharing stdout with
AGENT-AUTHORED session names, which let a far agent name a session after the marker and truncate the
listing. A second plain invocation is ~0.10s against a 2s poll — the handshake is the cost and
`multiplex` already paid it — so the optimisation bought nothing.

**And I had the safety direction backwards.** My first cut KEPT the last pane set when a poll could
not ask it, which reads as cautious and is the opposite: the rows are replaced every poll and the
kept set is not, so a session that appeared since is absent from it and reads `offline` — the exact
class twice shipped. It is assigned unconditionally now. Review also found the header counting a
remote row `● running` while the row drew `○ offline`, since the arms below read a posture the far
ledger froze.

Added beyond the report: a pane set matching NONE of a host's sessions is discarded, which closes
the mistyped-`socket` case; and the host LABEL, which is editable at `Settings → Remote hosts → r`,
was still described in six places as "what the rows show" — the rows stopped showing the host when
the sections became machines.

**Follow-ups** — RECORDED NOT FIXED: the pairing is name-based, so a future change to
`session_names.rs` is a fleet-wide false `offline` against a host that has not upgraded; the
skew-proof form is the far host reporting its own name through `SessionSummary`. Also: two
integration tests (`job_scheduler::supervisor_selects_a_live_multi_choice`,
`pmd_refresh::a_live_pmd_restarts_itself`) fail intermittently under the full serial run and pass in
isolation — two runs disagreed about which — so they are flaky on this laptop, not caused here.

---
<!-- SECTION:FINAL_SUMMARY:END -->
