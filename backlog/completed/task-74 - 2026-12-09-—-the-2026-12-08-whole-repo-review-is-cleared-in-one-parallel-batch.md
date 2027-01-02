---
id: TASK-74
title: >-
  2026-12-09 — the 2026-12-08 whole-repo review is cleared, in one parallel
  batch
status: Done
assignee: []
created_date: '2027-01-02T11:02:12Z'
labels:
  - journal
dependencies: []
ordinal: 74000
workflow_history:
  - at: '2027-01-02T11:02:13Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the last seven rows, fixed by six agents in parallel worktrees and applied
together. Four regions the coverage gate paid for were REMOVED rather than tested (the codex submit
loop's trailing `Ok(())`, `write_cancel_receipt`'s `ok_or_else(String::new)?`, `classify_dialog`'s
`get(start..)?`, `render_help`'s two-armed clamp); `board_wheel_column` keys its changed-selection
answer on `(host, id)`; the step/job transcript is TAILED instead of re-rendered whole every frame;
`last_status`/`last_plan` are capped like every sibling copy; the Remote-hosts list pads in COLUMNS;
pmd's parser answers 2 for every usage error and the nudge takes the checkpoint path it is given.
Three stale comments and a duplicate `goal_is_empty` went with them.

**Why** — the 2026-12-08 review's surviving rows. They are independent and touch disjoint files,
which is what made a fan-out appropriate where the two `risk` rows were not.

**What the combined review then found** — six agents each verified only their own module, so a
seventh read all of it:

- **A commit of mine captured the reviewer's in-flight revert.** I committed while it was measuring
  red-on-revert IN MY WORKING TREE, so `render_transcript_tail` was committed as
  `render_transcript` — the tail fix half-reverted, silently, in a green tree. The fan-out agents
  had worktrees; the reviewer did not. Amended.
- **The backlog row for the ledger cap was WRONG, and the agent was right to deviate.** The row
  said the staleness streak reads the raw report fields so capping storage could not affect it.
  `cap_detail` one-lines, so capping storage alone would have made a stored `"wire it then test"`
  never equal a raw `"wire it\nthen test"` — no multi-line prose could accrue staleness again. The
  comparison moved to the stored form.
- Two pointers aimed at `docs/decisions.md` entries that did not exist; a measurement narrative was
  ADDED to source against the comment policy; a six-line comment stood where one line plus a
  pointer belongs; and a `#[allow(clippy::too_many_arguments)]` was bought by a change that alters
  no emitted byte. All fixed — the constructor is gone and callers use a struct literal.
- **Two tests claimed more than they prove.** The log call-site test is green against the unfixed
  code and CANNOT be otherwise: the tail renders byte-identically, so no test there can be red on
  revert. It now says it is characterization and names the equivalence test that does the pinning.
  The multi-line staleness test's headline assertion also passed before; its doc now says which
  assertion catches the half-applied state.

**Evidence** — `build --locked`, `fmt --check`, `clippy --all-targets -D warnings`, 2898 tests,
`cargo audit`, `repo_contract_test.sh`, `install_sh_test.sh`. Red-on-revert verified by review for
five of the six fixes; the two that cannot be (byte-neutral changes) say so in their own test docs.
The Remote-hosts fix was checked ON SCREEN at 100x28, not only by its test: an 18-column CJK label,
a 6-column ASCII one and a mixed one all start their target column at the same screen column with
the state word intact.

**What is NOT done** — fix #1 added no tests at all for its four removals, deliberately: a test for
an impossible input documents a falsehood. Review checked each removal's surviving invariant is
pinned elsewhere and agreed. The probe in the tail fix still scans an all-empty log in full, which
the decision entry states rather than hides. Review also reported the same exit-code split in pmtui's own
parser; that one is MEASURED FALSE — all four of its usage errors already exit 2 and print the
usage document — so there is no row for it.

**Follow-ups** — 7 rows, every one found AFTER the review it closes: two tests that race wall-clock
state they do not control, the missing TIME bound on an ssh read, the hard floor's ASCII-only
folding, a marker wrapped across pane rows, a capture over the bound, and pmtui's parser. The local
coverage gate still cannot run on this laptop, so CI's `tests` job remains the authority on the
per-file 95% bar — and four files just had regions deleted, which is the one thing that could turn
fix #1 red.

---
<!-- SECTION:FINAL_SUMMARY:END -->
