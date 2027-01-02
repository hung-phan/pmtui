---
id: TASK-177
title: 2026-12-22 — a design was written, refuted, and withdrawn without being built
status: Done
assignee: []
created_date: '2027-01-02T11:03:56Z'
labels:
  - journal
dependencies: []
ordinal: 177000
workflow_history:
  - at: '2027-01-02T11:03:57Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — docs only. `docs/decisions.md` gains "a chat child records no server incarnation,
and that is correct". `docs/review-backlog.md`'s autopilot-flake row records the ten-run result. A
spec, `docs/superpowers/specs/2026-12-22-a-chat-child-records-which-server-started-it.md`, was
written and then DELETED rather than landed — the decision entry is what survives of it. No source
file changed.

**Why** — a chat child's `launch.server` is `None` for every one this build has launched, and the
spec argued that was a gap worth closing. An independent review refuted its motivation before any
code: every reader of an `Attested` verdict is gated on `LaunchKind::Job`, so the false reason string
the spec said a person would read cannot be printed for a chat child on any build; and the "never
prunable" it called a defect is the contract a broker test states in words. The spec's own mechanism
was sound, which is what made it dangerous — a correct implementation of a change with no reason to
exist, carrying a `Copy` derive change, a `.status()`→`.output()` switch, a stub that would have to
emit a new format, and one test that asserts exact slice equality on the very command it would edit.

**Evidence** — the two refutations were checked against the code rather than accepted: the three
`attest` call sites in `src/` are `spawn_harvest.rs:142`, `:272` and `:416`, gated by the
`LaunchKind::Job` filter at `:62-66` (covering `:142` and, via the `cancel_asked` arm at `:99`,
`:416`) and the `receipt.kind != LaunchKind::Job` refusal at `:219` (covering `:272`). All eight
file:line citations in the new decision entry were opened and confirmed one by one; a ninth — a
cross-reference to a decisions entry titled "forgetting a row is not deleting its work" — was found
to name an entry that DOES NOT EXIST and was replaced with the spec link. That is the third false
claim of this shape this series has produced, and the only one caught by its author.

The autopilot flake measured: ten consecutive runs of
`autopilot_dial::autopilot_off_stops_the_nudges_without_killing_the_session` on `main` at `fb6d16f`,
the tree CI failed one run of, came back 10/10 PASS. Linux local evidence is now 50 clean runs
against one CI failure, so the remaining difference is CI's environment against a local run — not the
platform, not the load. The loop's actual question is still open: nothing failed, so no pane was
captured, and whether the row label never appeared or appeared and was overwritten is unanswered.

The gallery ran at all three matrix sizes and wrote a complete capture set for each, which the
harness does not do for a size whose assertions fail. One suspected narrow-width defect was raised
and withdrawn in the same pass: at 80 columns the view tabs read as `1    2    0`, three bare digits,
in the plain capture — but the `.ansi` shows three reversed chips with the current view UNDERLINED,
which is the designed badge-only tier (`render/status.rs`, `TAB_MIN_W` 33 / `TAB_LABELS_W` 84) and
whose comment says the location cue must not be what narrowness removes. The plain text drops
exactly the styling that carries the meaning. `.claude/skills/pmtui-ui-testing/SKILL.md` gains that
as a gotcha, because the skill said to capture colours without saying when doing so is mandatory.

That skill edit then FAILED CI, which is worth recording rather than quietly fixing. An earlier draft
of this entry said no `cargo` gate was run "because no source file changed" — wrong, and wrong in a
way the suite catches: `src/skills/tests/plain_language.rs` enforces ASD-STE100 on every SHIPPED
skill, so a `.claude/skills/**/SKILL.md` edit is under `cargo test` exactly as source is. The gotcha
as first written tripped both `every_shipped_skill_keeps_its_sentences_short` (22 and 28 words
against a 20-word cap) and `no_shipped_skill_stacks_clauses_behind_an_em_dash`. Rewritten in short
sentences with no em-dash aside; `cargo test --lib skills::plain_language` is 4 passed, 0 failed.

The review did not build, test, or exercise real tmux either — its breakage claim about the `-e`
ordering assertion is read from the slice equality, not observed failing, and the decision entry
inherits that limit.

**Follow-ups** — The forget verb stays unbuilt behind its two open decisions; if it ever needs to
attest a chat terminal, the decision entry carries the `AlreadyAlive` trap and says the guard belongs
at the driver, not the broker. `pmtui-codex` has not appeared in the peer list this whole window;
every review here came from subagents.
<!-- SECTION:FINAL_SUMMARY:END -->
