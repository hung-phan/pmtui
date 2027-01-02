---
id: TASK-164
title: >-
  2026-12-21 — two more blockers from the same reviewer, and the split that
  answers both
status: Done
assignee: []
created_date: '2027-01-02T11:03:43Z'
labels:
  - journal
dependencies: []
ordinal: 164000
workflow_history:
  - at: '2027-01-02T11:03:44Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::retire` (no driver, so it cannot kill), `drop_row` shared with
`remove`, `Reach` deciding how far a removal may go, `endpoint_of` moved out of `App` so
`pmtui session --remove` reads the one rule, the orphan sweep refusing an empty receipt socket, the
cancel probe deferring on `Err`, `asked_to_stop` keyed by request id, and a `FakePane` that reports
a socket.

**Why** — `pmtui-codex` rebuilt the working tree and ran six more real two-dashboard handovers. The
previous entry's work still let NORMAL AUTOMATIC COMPLETION kill an unrelated pane, because the
sweep resolved the endpoint correctly and then retired through the HUMAN's removal path; and once
that was refused, a finished foreign row stayed enabled for ever under a status line that said
"retired". My refusal also read the row alone, so it missed the receipt evidence in exactly the
legacy case the work exists for, and my own doc comment claimed both "Unknown REFUSES" and
"proceeds".

**Evidence** — routing retirement back through `remove_project` reddens
`finishing_a_job_elsewhere_kills_nothing_on_this_server`. Seven new tests cover the split, the
absent-evidence path, the rowless receipt that names no server, and retirement touching no terminal.
One harness fix mattered on its own: `FakePane` reported no socket, which hid the second blocker
from its own test, so it now reports the test dashboard's socket as the real driver always does.
Real-tmux was 77/0 before these edits and is re-run after.

**Six review rounds, six real defects** — each pass by `pmtui-codex` found a genuine defect in the
fix for the previous pass's defect, and every one came from running the product over two real tmux
servers or from reading the source, never from a summary. The last three were not about sockets at
all: a report that claimed a retirement which did not happen, an identity gate that sat below the
writes it was supposed to guard, and — twice — a test of mine that passed for a reason other than
the behaviour it names. One round found a change I had REPORTED AS LANDED that was not in the tree:
a python edit aborted on a later assertion, silently rolled the whole script back, and I re-applied
only the blocks I happened to re-run by hand. Verify the symbol, not the memory of typing it.

**And a third pass found the ordering** — the same reviewer then cleared both blockers against the
rebuilt tree and held the new retirement path for two failure boundaries it shares with the old one:
a result lost when the parent's directory could not be written, and a row stranded enabled when the
answer landed but the cleanup failed. Both are now fixed — the answer gates the retirement, and a
durable answer with an unfinished cleanup is resumed from the receipt — with the cancel writing its
receipt before clearing its marker, `retire` revalidating the launch under the lease, and the status
line reporting what actually happened. Two more mutations, each reddening its own test.

**Follow-ups** — `is_alive` collapsing every non-zero tmux exit to `Ok(false)`, which is a `Driver`
contract change and is now in `docs/review-backlog.md`.
<!-- SECTION:FINAL_SUMMARY:END -->
