---
id: decision-333
title: a far job's transcript is fetched when a human looks at it
date: '2027-01-02T11:00:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, on "when i view the schedule output, i cannot see anything if i am not in the host".

**It was not a remote-only bug, and that is the part I had to find before designing anything.**
Locally a finished job shows its whole transcript: the wrapper tees the agent's stream to
`job.log`, which OUTLIVES the pane, so `PreviewLog::Job` renders it after the job ends. Remotely
there is no `job.log` to read — the far branch captures the far tmux PANE, and a job's pane is gone
the moment it ends. So the panel fell to
`"the job is over — its result is on its parent's receipt"` and drew nothing.

That sentence is wrong twice over. It sends a human to a file on another machine, and a SCHEDULED
job has NO PARENT at all (`docs/SPEC.md`: "The row of a scheduled job has no parent. The product
MUST NOT invent one"), so for exactly the rows this was reported against it named a receipt that
does not exist.

**Chosen.** The owning host is asked for the same rendered transcript, through the slot machinery
the pane capture already uses.

- `pmtui session --job-log --id <job-id> [--lines N]` — a READ verb, for `--audit`'s reason: a
  dashboard on another machine needs a surface only the owning host can read. It is the INVERSE of
  every other verb's gate — job rows ONLY, where the rest refuse them — and the bullet in
  `docs/INTERFACES.md` says so, because it reverses the rule a reader has just learned from every
  verb above it.
- THE FAR SIDE RENDERS. It answers `render_transcript_tail`'s output, not raw stream-json: cheaper
  over ssh, and the reader never parses another machine's JSON. Its default depth IS the local
  preview's `PREVIEW_SCROLLBACK` constant, not a copy of its value — two `600`s drift the first time
  one is tuned and nothing fails when they do.
- `RemoteFleet::job_log`, a background fetch keyed `(ssh, id)`. NO TTL ON SUCCESS, unlike a pane
  capture: the preview asks only when the far pane is gone, and a job that has ended never writes to
  its log again, so a second fetch could only return the same bytes at the price of another round
  trip every `PREVIEW_TTL` for as long as the row stays selected. A failure retries on its own
  slower clock.
- ASKED ONLY FROM A FOCUSED PREVIEW WHOSE FAR PANE IS GONE. That is what makes it affordable at all:
  one ssh round trip per finished job a human actually looks at, rather than a transcript per row
  per poll. A running far job needs none of it — its pane is still there and the capture already
  shows the same bytes.
- `JobLog::{Loading, Text, Nothing}`, because "nobody has asked yet" and "this job reported
  nothing" are different sentences. Wording the second as the first leaves the panel loading for
  ever, which is the defect
  `a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever` fixed one
  surface over.

**The answer is another machine's AGENT'S OUTPUT, drawn on this terminal.** `parse_job_log` bounds
it at 1 MiB before `serde_json` walks it, and strips every control byte, bidi and zero-width
character. Newlines SURVIVE — the panel draws one rendered line per row, and dropping them collapses
a run onto one line. A TAB BECOMES A SPACE rather than nothing: measured, dropping it drew
`red\tgap` as `redgap`, which misreports the agent's output instead of sanitising it, while keeping
it moves the cursor on a panel drawing fixed columns. `parse_remote_steering` KEEPS tabs for the
opposite reason — that text seeds an editable field a human saves back, where a dropped tab reads as
an edit.

An ABSENT field is a build without the verb, told apart by the CONTRACT and never the wording: an
older pmtui answers `unknown argument "--job-log"` with exit 2 and a new build's own usage error
does too. It reads as "nothing to show", which is the honest thing to draw either way.

`PreviewLog::RemoteJob` is its own variant rather than `Pane`: the far side already rendered it, so
it is the same PLAIN text the local `Job` arm produces and is drawn by that same arm — the `Pane`
arm wraps and styles an ANSI capture, which this is not. `stream_json` emits no escapes at all, so
the far view is content-identical to the near one and the sanitising above costs no fidelity.

**LIMIT, STATED.** A job that SUCCEEDS retires: its row and its `job.log` are deleted
(`docs/SPEC.md`'s outcome table — `done` and `cancelled` retire, `needs_human`, `failed` and
`ended_without_result` are kept). So a successful far run has no transcript to fetch ON ANY MACHINE,
and this reaches parity with the host for exactly the outcomes the host itself keeps. Surfacing what
a successful run achieved needs its RECEIPT, which outlives the row, and that is a separate
capability.

**Consequence.** Two of the three render tests fail with the arm reverted. The third asserts a
negative about a path the old code did not have, so it CANNOT pin the fix, and its comment says so
rather than implying otherwise — it pins the cost guarantee forward, against a later change that
fetches eagerly.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

