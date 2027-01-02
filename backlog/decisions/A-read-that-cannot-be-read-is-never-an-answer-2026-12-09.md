---
id: decision-81
title: A read that cannot be read is never an answer (2026-12-09)
date: '2027-01-02T10:55:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — four guards, from the first batch of the review backlog:
  `job_engine::stops`' two dialog paths treat an EMPTY capture as a failed read and keep the stop;
  `tmux::real::submit_proven` refuses to call an empty capture proof of a codex submit;
  `spawn::list_receipt_ids` sorts before it caps; and a DUPLICATE host label refuses a delegated
  verb instead of resolving it with `find`.
- **Why** — one shape, four places: a value that means "could not read" was being read as a fact.
  `capture_tail` maps a nonzero tmux exit to `Ok("")` under a comment saying "diagnostics only, so
  empty is fine", which is true of its other callers and false of these. Reading it as "the prompt
  changed" CLEARED A HUMAN'S ANSWER — the one thing in that path only a person can retype — and
  reading it as "nothing in the composer" reported a codex send as submitted when its bytes never
  went, against the invariant that a failed proof is `SUBMIT_UNPROVEN` and exit 1.
- **The listing one is the same mistake about ORDER.** `.take(MAX_RECEIPTS_LISTED)` ran on the
  `read_dir` iterator, so past the cap the returned set was whatever the directory yielded first —
  and receipts are tombstones that are never removed, so a long-lived project reaches it and
  `spawn --status` can omit a child that just finished, permanently. `MAX_RECEIPTS_SCANNED`
  (16 × the cap) keeps the work bounded; the sort now decides what is returned.
- **And the label one refuses rather than picks, IN ONE RESOLVER.** `RemoteHost::display` is the
  match key, nothing stops two hosts sharing a label, and `find` sent everything aimed at the
  second host's rows to the first — `d` included, which is `--remove --yes` over there.
  `AGENTS.md` already stated the hazard; nothing enforced it. `RemoteFleet::host_by_label` answers
  `None` for 0 OR >1 matches, and all five consumers go through it: `remote_target` (the delegated
  verbs), `deliver_remote` (`s` and `--answer`), `remote_session_root` (`Enter`'s attach and the
  confirmations), `render::preview`'s `remote_pane`, and `message_cli` (no dashboard, so it
  repeats the predicate).
- **FIVE, because the first cut fixed ONE and said the verb was safe.** It closed `remote_target`
  only, leaving `s` — the verb that carries prose a human typed — still delivering to whichever
  host was configured first and reporting it delivered, while this entry claimed the guarantee.
  That combination is worse than the unfixed bug: the next reader trusts the entry. Found by
  review. `a_duplicate_host_label_refuses_the_composer_too` fails on revert by printing the
  `--message 'h'` argv that crossed to the wrong machine.
- **The same empty-capture mistake lived in a THIRD place**, `dialog_advice::apply_dialog_verdict`,
  which recorded `Interrupted` and told the human "the interactive prompt changed before its
  delegated choice returned" — untrue — and discarded the decider run, every reap tick while the
  pane stayed unreadable. It routes into the `Err` arm's honest wording now.
- **A scan cap was the wrong shape for the listing.** The first cut kept a `.take` at 16 × the
  output cap, which moved the non-determinism out by one multiple instead of removing it and
  bounded only VALID receipt names — so the "pathological directory" it claimed to protect against
  was read in full anyway. The function opens no file, so walking the directory costs what
  `read_dir` costs: sort + truncate, no cap. Found by the same review.
- **Evidence** — each is red on revert. The label ones are sharpest: with the guard disabled the
  tests print the `--pause` and `--message 'h'` argv that crossed to the FIRST host.
  `submit_proven` is a pure predicate precisely so the empty arm has a unit test; the proof lived
  inside a method only real tmux could reach, which is why an unreadable capture passed for proof
  for as long as it did. The two `stops.rs` branches have tests now — the first cut shipped with
  NONE, so "red on revert" was not true of that fix when it was claimed.
- **Stated cost** — a pane that is alive and PERMANENTLY blank now keeps its dialog stop open
  where it used to clear it. That is the conservative direction and it is deliberate: a human can
  close a stop, and nothing can retype an answer this path threw away.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

