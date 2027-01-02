---
id: TASK-113
title: >-
  2026-12-17 — an independent review corrected the child listing, and the
  verification list is now complete
status: Done
assignee: []
created_date: '2027-01-02T11:02:51Z'
labels:
  - journal
dependencies: []
ordinal: 113000
workflow_history:
  - at: '2027-01-02T11:02:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `spawn_status.rs`: the listing projects its own `StatusWork` (every inner field
always serialized, `touched` cut to 16 with the real `touched_total`) instead of embedding the
receipt's `ReceiptWork`, and the plain line names a branch only when a commit is on it.
`tests/spawn_cli.rs`: the "null not absent" assertion now uses `contains_key`, every inner field is
asserted, and a new test pins the cap and the commit gate. `skills/pmtui-spawn/SKILL.md`: the
checker is told to read the branch with `git diff <base>..<branch>` rather than check it out, and
the `touched_total` sentence says what the field means. `skills/agent-manager-coordinator/SKILL.md`:
step 4 says the DISPATCH command reports `queued` and that such a request is absent from the
listing; step 2 names `kind: chat`. `docs/INTERFACES.md` and two new `docs/decisions.md` entries
answering the two from earlier today.

**Why** — the entry below this one recorded a change whose own stated contracts were false. An
independent review agent, given the diff and no access to the author's reasoning, ran the built
binary against a hand-made receipt and showed that `"work"` emitted `{"branch": "…"}` alone on the
clean case, because `ReceiptWork` skips four of its five fields; that the plain line named a branch
holding nothing, because the harvest sets `work` from the worktree and not from the commit; and
that the test cited as proof of "null not absent" passes against a build that omits the field,
since serde_json's `Index` answers `Null` for a missing key. It also found that a coordinator
following the new step 4 would silently lose every request over the ceiling of 16, which have no
receipt and so never appear in the listing at all.

**Evidence** — the previous entry's "NOT RUN" list is now run and green: `cargo audit` (5
pre-existing allowed warnings), `bash tests/coverage_test.sh` ("every production file is at least
95% for regions, functions, and lines", exit 0), and the mandatory ignored tmux integration suite
(76 passed, 0 failed, 762s, including every `spawn::` test). Full list re-run after these fixes.
The `remote::tests::fleet` flake described below is unchanged and still reproduces on stashed
`main`. NOT RUN, with reason: the LLM nudge judge and the real-codex identity gate — this change
touches the `pmtui-spawn` and coordinator skill texts, not `skills/agent-manager-worker`, the nudge
prompt, or the codex turn hook.

**Follow-ups** — unchanged from the entry below: the parent `wake_generation` bump and the
`list_receipt_ids` mtime fix are still unlanded, and the two refused candidates are still refused.
The review also left two smaller observations not acted on: `render_json`'s `queued` envelope
carries no detail text for an agent to read, and most of the `done`-arm skill additions sit on
continuation lines that `plain_language.rs` does not scan, so the STE100 guarantee covers the
standalone section only.
<!-- SECTION:FINAL_SUMMARY:END -->
