---
id: decision-152
title: 2026-12-10 — a wrapped dialog question is shown whole
date: '2027-01-02T10:56:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `PaneDialog::display_question()` is what a person reads: the stop's question,
  its status line, the fallback stop and the decider-skip audit record. It joins the rows above the
  anchor ONLY when they read as one sentence: walking up, every row starts in lowercase until one
  starts in uppercase. Any other row aborts the join, and so does a trust anchor (cut from the
  middle of a row). `PaneDialog::question` is unchanged.
- **Why** — the backlog row "a wrapped question reads as a fragment to the human". `docs/SPEC.md`
  promises the complete question on the Answer surface, and a wrapped one arrived as
  `upstream mirror now?`.
- **Rejected**
  - Changing `question` itself: it is the dialog's IDENTITY. `identity_fingerprint` hashes it, and
    `stops.rs` matches a legacy stop (no fingerprint, a `stop-<id>-dialog-<ts>` id) by it, so
    changing it would clear every such stop on the first tick after an upgrade. New stops store
    the whole text as `stop.question` and match on the fingerprint.
  - `authority_text()` for display, which the first cut used, joining any lowercase anchor to
    everything above. An independent review found three ways it misleads:
    - It glued a Claude choice dialog's chip row: `☐ Formatter Which formatter …`.
    - It joined prose or a banner onto a lowercase question that was never wrapped (`git push
      now?`).
    - It joined the codex trust anchor to the rows above it.
    It also put rows that `context_hash` deliberately keeps out of human-facing stops into a stop
    that other agents read through `message --list`.
- **Limit**
  - A wrap before a word in uppercase, a digit, punctuation or a script without letter case still
    shows the fragment, as before.
  - The second review found that a capital MID-sentence (`… to the` / `External Auditors and` /
    `delete it?`) stopped the walk early. The partial join read as whole while missing its
    subject. Now a "start" with more words above it refuses the join and shows the fragment.
  - A row of prose starting in uppercase with no final punctuation, directly above a lowercase
    question that is not wrapped, can still be joined.
- **Not in this change** — the decider's consult, and the Decisions view's "Asked" line for a
  dialog the decider WAS consulted on, still show the fragment (`docs/review-backlog.md`).
- **Evidence**
  - `a_wrapped_dialog_is_parked_with_its_whole_question_and_still_matches` fails with the
    fragment restored.
  - `a_stop_parked_by_an_older_build_still_matches_a_wrapped_dialog` fails when the legacy match
    compares the new text.
  - `the_display_question_is_one_sentence_or_the_anchor_row` covers the chip, unwrapped and banner
    shapes, and `a_capital_mid_sentence_does_not_start_a_partial_join` fails with its guard removed.
    `a_trust_anchor_is_never_joined_to_the_rows_above` and
    `the_display_question_joins_a_wrap_and_leaves_a_heading_out` cover the rest.
  - A real pmd on a scratch registry, against a pane drawing a wrapped `publish` dialog, parked the
    whole question, and the dashboard's stop block drew it. That pane was drawn by hand, not by a
    real claude.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

