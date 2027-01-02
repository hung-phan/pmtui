---
id: TASK-183
title: >-
  2026-12-22 — the backlog loses three rows, and the kill row gains a
  reproduction
status: Done
assignee: []
created_date: '2027-01-02T11:04:02Z'
labels:
  - journal
dependencies: []
ordinal: 183000
workflow_history:
  - at: '2027-01-02T11:04:03Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` only: three rows removed, one sharpened. 32 open rows to
29. Their substance is recorded here, which is where a closed or refused row belongs.

**Why** — a backlog row earns its place by telling the next agent to do something. A row whose fix
has landed, or been refused, or was never planned, costs a reading and returns nothing.

**The three removed, and where each went.**

1. **`src/tmux/real.rs` · `liveness` · "a socket path is an address, not a server process"** — its
   fix is BUILT. `pmtui-codex` specified binding the observed server to a process incarnation at
   launch, taking the identity and the listing from ONE responding server, and accepting a negative
   listing only from that same incarnation. That is `observe_server` returning
   `#{pid}:#{start_time}`, `attest` comparing it against `launch.server`, and `may_prune` admitting
   only `ThisLaunchIsGone` — with `Unverifiable` retaining the files, which is the row's own
   "rows launched before this evidence exists keep conservative retention". Its last caveat is met
   too: an empty `list-sessions` needed an UNCONDITIONAL identity in the same connection, and
   `observe_server` carries one.
2. **"chat children have no recorded incarnation"** — its fix was designed, reviewed and REFUSED the
   same day. → `docs/decisions.md`, "a chat child records no server incarnation, and that is
   correct". The CLAIM was true and stays true in that entry: `d`, `remove` and restart do operate on
   chat children; they are human verbs that do not read `Attested`, which is why a true claim did not
   make the fix right.
3. **`settle_without_row` · "two hold arms are unpinned"** — "Fix — none planned", recorded so the
   arms read as deliberate. That is a note about code, not work to do, and it belongs in the comment
   at the site rather than in a queue.

**And the row that got more important, not less.** `pmtui-codex` REPRODUCED "a kill that never
reached a server reports success" against `aedc818`, with no replacement server: an inert child still
working, only its private socket pathname moved, its pane independently verified. `session --remove
--yes` returned 0, `changed: true`, "proj: removed" — the original pane still alive, the checkout and
row gone. The connection error was normalized to `Ok(())` by `session_already_gone` BEFORE the new
`Err` guard could see it.

So "a kill that failed stops the removal" does NOT close it, and the reason my decision entry gave
for deprioritising it — that a terminate outcome can only ever be address-level — was right about
identity and wrong as a reason to retire the distinction. The fix does not need identity: it needs
MUTATION EVIDENCE. Exit 0 means an addressed server executed the kill; a connection failure or an
unclassified nonzero confirms no kill and must not authorize cleanup. Idempotent restart callers keep
`session_already_gone`'s behaviour, which is what it exists for.

`bash tests/repo_contract_test.sh` ok. Docs only.

**Follow-ups** — the unconfirmed-kill fix is the next change and is the most valuable thing open: it
is the only row with a reproduction attached. The substitution row stays separate from it on
`pmtui-codex`'s explicit instruction — a strict unconfirmed outcome fixes silence, binding the kill
to the expected server fixes substitution.
<!-- SECTION:FINAL_SUMMARY:END -->
