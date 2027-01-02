---
id: TASK-270
title: >-
  2026-12-31 — codex ran the three acceptance states I had just filed, and found
  a defect doing it
status: Done
assignee: []
created_date: '2027-01-02T11:05:31Z'
labels:
  - journal
dependencies: []
ordinal: 270000
workflow_history:
  - at: '2027-01-02T11:05:31Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
I closed #298 having written a backlog row for three states nobody had run: a replacement at
`Claimed`, at `Staged`, and a failed exec with work in flight. `pmtui-codex` ran all three on the
merged commit within the hour, using a private COPY of the broker under the existing
`scheduler_server` fixture — so the test runner never had to replace itself, which is the obstacle I
had treated as the reason it needed a whole new integration profile. Four scenarios, 8.13s.

All three hold. `Claimed` and `Staged` each gave the same pid, a new inode, exactly one engine
invocation, `Done`, zero rows. A non-executable replacement at `Ready` left the OLD broker holding
the lease and harvesting `Done` with one launch. Under contention it exited `Contended` with one
launch, and a successor harvested `Done` with still one launch.

And it found a real defect in the thing I had just shipped: **18 failed exec attempts and 36 log
lines in one failed-exec drain** (I first reported that as "inside one 8s drain" — the 8.13s was the
whole four-case run). `refresh_or_log` returns only on failure and writes two lines per attempt,
and I had put it on the frame cadence — so a replacement that would not exec buries `pmd.log`, which
for a pmd-launched broker is the file a person reads when something is wrong. Asking `replaced`
first separates "nothing changed" (ONE metadata lookup, every frame — `build` caches the baseline,
which is why the "two stats" I kept writing was wrong) from "the exec failed" (back off 60s).
The same inode is still retried, because a missing exec bit someone fixes has to be picked up.

Two things I took from this beyond the fix. The private-copy trick means the cheap in-process halves
were always available — `a_successor_at_claimed_launches_once` and its `Staged` twin exist now, and
writing them took minutes, so "a test binary cannot replace itself" was true but was not the whole
answer. And `next_refresh_attempt_after` is extracted purely so the backoff decision is reachable at
all, which is the same shape as the `unlinked_image` split earlier today: where a function's real arm
needs the process replaced, the DECISION has to be somewhere a test can stand.

THE FIX NEEDED A SECOND ATTEMPT, and codex caught that too. I made the UNCHANGED check wait
`REFRESH_MS`, writing that it "keeps the frame cadence" — it does not; phases advance at
`READINESS_GAP_MS`, five times faster. Replacing the executable while `Claimed` and polling
`/proc/PID/exe`, codex saw `Staged` at +120ms and `Launching` at +440ms both on the OLD inode, with
the new image at +631ms: the exact stale-code staging the frame-top check exists to prevent,
reintroduced by the delay meant to quieten the log. Worse, my own test had pinned that 500ms as the
contract. The delay now applies only to a failure.

That is the second time today a test of mine encoded the defect rather than the requirement — the
first was the retry that a `break` mutation left green.

→ `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
<!-- SECTION:FINAL_SUMMARY:END -->
