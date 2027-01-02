---
id: decision-248
title: 2026-12-23 — a named socket nobody answered is not an empty one
date: '2027-01-02T10:58:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Closing "three more readers collapse silence": ONE guarded, TWO refuted. The row's line numbers were
stale — `git show 3241165` resolves `:628` to `recover_row`'s `Attempted` arm and `:845` to
`child_terminal_running`, and `src/tmux/activity.rs:348` never held the code the row describes
(`activity.rs` is 318 lines and contains no `observe`).

**GUARDED: `spawn_phases.rs`, `recover_row`'s `Attempted` arm.** It RECORDS the silence as a claim.
A negative probe called `finish_attempted`, writing `OutcomeUnknown` and publishing a FINAL receipt
reading "a dashboard stopped before it confirmed X's launch, and ITS TERMINAL IS GONE". `precheck`
then returns that outcome and `Done` for ever, so the sentence is the permanent answer to the parent
agent. `TmuxDriver::is_alive` runs `has-session` and answers `Ok(false)` for an unreachable socket
exactly as for a session that really ended, and `.unwrap_or(false)` folded a probe that COULD NOT RUN
into the same `false` — so a parent was told a child it can still attach to is over.

`observe_server` replaces `is_alive` + `pane_dead` (a swap, not a second probe), through a
three-valued `ChildPlace { Running, Gone, Unanswered }`. Only `Gone` — a server answered and did not
hold a live pane — may say "its terminal is gone". Silence now NAMES THE SOCKET and says the child
may still be running and its files are kept. An unreadable `pane_dead` keeps `Running`, which is that
probe's documented default and the answer that records nothing.

**Deliberately NOT re-parked on `Unasked`, and this is the judgement call.** `ServerAnswer::Unasked`
means "no server at that address, OR this process cannot reach it", and the FIRST is the ordinary
gone case for this arm: `Attempted` is the window before any session exists, a tmux server exits with
its last session, and the dashboard that owned the socket is by definition gone. Re-parking would
hang the recovery this arm exists for, and the arm has no deadline of its own to escalate from —
which "silence is not an orphan" requires. Separating the two needs a FOURTH `ServerAnswer` variant
shared by every reader of the type; that is its own row. So on `Unasked` the parent still gets a final
`outcome_unknown` rather than a retry — only the SENTENCE is now true.

**REFUTED: `child_terminal_running` is not a second site.** `grep -rn` returns exactly two lines, the
definition and ONE caller — the arm above. It holds no claim and records nothing, so it is that arm's
probe. Guarding it separately would have been the by-analogy move.

**REFUTED: `tmux::observe` was already fixed the same day** by "silence is not an orphan". It returns
`Observation::CannotObserveYet`, which `supervisor.rs` takes in the same arm as `Running`. No change.

`docs/SPEC.md` gained the guarantee, because the retirement rule already said it for a row that names
no server and the code kept it in one place and not the other.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

