---
id: TASK-224
title: >-
  2026-12-30 — the fork-window lock bug, for the third time, written by me after
  fixing it
status: Done
assignee: []
created_date: '2027-01-02T11:04:44Z'
labels:
  - journal
dependencies: []
ordinal: 224000
workflow_history:
  - at: '2027-01-02T11:04:45Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `a_dashboard_that_loses_the_lease_asks_for_it_and_stops_asking_once_it_has_it`
waits for the broker lock to be observably free after dropping its lease, instead of stepping
straight into code that takes it with one `try_acquire`. The three locks the hand-over tests expect
to be free now use `acquire_free_lease`.

**Why** — CI failed it on #252, which touches none of that code. `step_spawns` takes the lock with a
SINGLE `try_acquire` and a test cannot retry that branch, so a sibling test's fork — holding the fd
dropped a line earlier until it execs — made the step silently do nothing.

THIS IS THE THIRD TIME THIS SESSION. #249 fixed two instances and wrote the reason down; `tests/
mod.rs` has carried `wait_until_free` for exactly this case, with a doc comment naming it, since
before any of this. I then wrote a fourth instance in #250 without applying what I had just
learned. The pattern to watch is not "a lock assertion" but "a lease dropped, then code that takes
the same lock once".

**Evidence** — the CI log names the line. It passes locally either way, which is why it shipped: the
devbox wins the fork race and a shared runner loses it.

**And then swept for the class instead of waiting for the fourth.** A scan of every `drop(held)` in
the test trees, for one followed within a few lines by code that takes the same lock ONCE and an
assertion that depends on it, found two more — `daemon::tests::sweep` before `daemon.sweep`, and a
SECOND one in `scheduler::tests::fire` before `keep_schedules`, in the very file #249 had already
fixed at a different line. Both are now guarded, 10 whole-lib runs clean. Neither has failed CI; they
were found by matching the pattern rather than by waiting for a red build.

**Follow-ups** — `tests/broker_headless.rs` lines 87 and 108 take the same lock with the single-shot
form, but nothing follows that depends on the acquire, so they are left alone rather than churned.
The scan is a grep, not a test: a new instance will not be caught automatically.
<!-- SECTION:FINAL_SUMMARY:END -->
