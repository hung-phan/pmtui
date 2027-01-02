---
id: decision-89
title: >-
  An absent pane outranks the capture that was kept for a failed read
  (2026-12-07)
date: '2027-01-02T10:55:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

Answers "A remote capture and a remote listing both fail by keeping what they had (2026-12-04)",
which stands as written — this entry bounds WHEN the keeping applies.

- **Decision** — in `render_preview`'s remote arm the `gone` guard is tested BEFORE the kept text
  (`src/bin/pmtui/render/preview/mod.rs`). The far tmux listing its sessions without this one is an
  ANSWER; the keeping exists for a FAILED READ, which is a different thing.
- **Evidence** — reported against a real paused remote row. `blackbolt` on the devbox read
  `enabled: false` with `pm-blackbolt-3289e252` absent from `tmux -L pmd ls`, and the dashboard
  still drew its whole conversation under a `blackbolt · live` title. The arms ran
  `Some(text) => PreviewLog::Pane(text)` first, so `gone` was reachable only by a row that had
  NEVER captured — every one of the three existing `gone` tests passes with the bug present,
  because none of them seeds a capture first. Verified with a scratch registry and a private tmux
  socket against the same real host afterwards: the title is `blackbolt · open` with "no agent
  running there — press Enter to resume it", while the genuinely live `prototypes` row on the same
  poll still renders its transcript.
- **The scrutinee still runs.** `remote_pane_log` is what kicks the background fetch off, so the
  guard is an arm and NOT a short-circuit above the `match` — otherwise a row whose pane came back
  would stop re-fetching until the next poll's set contradicted `gone`. This is why the arm is
  `_ if gone` rather than a wrapping `if`.
- **AND `pane_gone` NOW ORDERS ITS TWO SOURCES BY AGE, NOT BY KIND** — which the arm order forced,
  and is the larger half of this entry. Review found the first cut shipped a worse bug than it
  fixed: `pane_gone` returned `!panes.contains(session)` from the poll's set whenever one existed,
  and promoting that to authority over a successful capture declares LIVE panes dead in two
  ordinary states. (1) The set is KEPT across a failed poll (`HostSnapshot::panes` says so in its
  own doc; `AGENTS.md` claimed the opposite until today and was simply wrong), and the far `pmtui`
  answering `--list` and the far `tmux` answering `capture-pane` are DIFFERENT PROGRAMS — a host
  mid-update fails the first while the second is perfect, so the set can be arbitrarily stale while
  the capture is current. (2) Even a FRESH set predates any pane started since it was taken, which
  is every resume, restart and fork, so for up to one `POLL_INTERVAL` (2s, against `PREVIEW_TTL`'s
  700ms) an enabled row read "no agent running there — its host has not started it" immediately
  after its host started it. Both are now decided by comparing the two answers' ages.
- **AND THAT NEEDED A SECOND CLOCK, which a second review caught before merge.** The first
  recency cut compared the capture's `at` against the snapshot's `fetched`, and those are not the
  same kind of thing: `at` is the `PREVIEW_TTL` RETRY clock, stamped on every attempt INCLUDING a
  failure, while `fetched` is a success stamp. Worse, `slot.gone = matches!(outcome, NoPane)` ran
  unconditionally, so one `Capture::Unreachable` ERASED an established refusal, kept the old text,
  and re-stamped the clock — and `pane_gone` read that as "present, as of now". An ordinary ssh
  outage (lid closed, VPN drop, a reaped `ControlPersist` master) therefore redrew a dead pane's
  transcript for as long as it lasted, which is THE REPORTED BUG, restored. So `PreviewSlot` now
  carries `answered_at`, stamped only by `Text`/`NoPane`; `Unreachable` changes no answer at all;
  and `pane_gone` reads `answered_at`, never `at`. The fold is split out as `apply_capture` so the
  discipline is testable without a real ssh — an outage is unreachable from a seeded slot, which
  is why the first cut's own test could not see it.
- **BOTH STAMPS ARE NOW TAKEN WHEN THE COMMAND IS SENT**, not when it returns. Review found case
  (2) only REDUCED otherwise: a round trip is ~0.1s warm but up to `CONNECT_TIMEOUT_S` (8s) cold,
  so a set taken BEFORE a pane existed could still land with a newer completion stamp than the
  capture that had already seen the agent. Dating each answer from the ask makes every "gone"
  claim the conservative one.
- **Evidence for that half** — read from the code and pinned by test, not from a live two-host
  run: `a_later_capture_overrides_a_pane_set_that_never_saw_the_session` FAILS against the
  set-first form, `an_unreachable_capture_moves_only_the_retry_clock` and
  `an_answer_is_dated_from_when_it_was_asked` both FAIL against the unconditional fold, and
  `a_capture_newer_than_the_pane_set_still_renders_the_running_agent` holds the frame. Each was
  checked by reverting its own production change. The old
  `a_polled_pane_set_answers_before_any_seeded_preview` named a precedence by KIND, so it is
  renamed to `a_later_pane_set_overrides_an_earlier_capture` rather than kept — the behaviour it
  described is the bug. `seed_panes_for_test` now stamps `fetched`, because a set with no stamp is
  an answer no reader counts; review confirmed by experiment that this changes no pre-existing
  assertion and kills no stale path (no test could produce a stale snapshot).
- **Rejected: reading the listing's `live` flag instead.** It is computed from `$TMUX` on the far
  side, which `batch()`'s ssh never has, so it arrives `false` for every row — the mistake the
  2026-12-04 entry already records.
- **Rejected: a freshness/staleness gate on the pane set alone** (ignore the set when
  `slot.error.is_some()` or it is stale). It fixes case 1 and NOT case 2, since there the set is
  fresh and successful and still predates the pane. Ordering by age covers both with one rule.
- **Consequence** — `gone` is now load-bearing for what the human SEES, not only for choosing an
  empty message. A pane set alone may never declare absence; the reader supplies the caution, as
  `App::refresh` does with `is_none_or`. Anything that makes the pane set authoritative again
  reintroduces both cases above. And note which guards actually protect this: of the four "silence
  is not death" guards, only the EXIT-CODE TEST feeds `pane_gone` — `refresh`'s `is_none_or`, its
  discard of a set matching no session, and `remote_view`'s `session_live` seed all feed
  `session_live`, which `pane_gone` never reads. An earlier draft of this entry and of `AGENTS.md`
  claimed all four, which would have let a later reader think the preview was covered by guards
  that do not touch it.
- **STILL OPEN** — `pane_gone` reads `slot.panes` raw, so it does NOT apply `refresh`'s discard of
  a set that names none of that host's sessions (the mistyped-socket and name-skew cases). The two
  readers of one field can therefore disagree. Unreachable in practice today because `panes_argv`
  and `capture_argv` share one socket, so a wrong socket fails the capture too — but the honest
  form is one accessor applying the discard, used by both.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

