---
id: TASK-194
title: >-
  2026-12-23 — the row nothing could place now has an exit, and it is a person's
  own answer
status: Done
assignee: []
created_date: '2027-01-02T11:04:13Z'
labels:
  - journal
dependencies: []
ordinal: 194000
workflow_history:
  - at: '2027-01-02T11:04:14Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::remove` takes `launched_on: Option<&str>`, and
`reach_for_removal` substitutes it for `Endpoint::Unknown` on a launched row — one arm, one place.
`pmtui session --remove --yes --launched-on <socket>` passes it; `App::remove_project` passes
`None`. The refusal now names the command that clears the row. Docs: `SPEC.md` (the removal rules),
`INTERFACES.md` (the modifier), `GUIDE.md` ("A row `d` will not remove"), `decisions.md`.

**Why** — `docs/review-backlog.md`, "a launched row nothing can place cannot be removed at all":
`remove` refused such a row and the harvest would not retire it either, so nothing could clear it.
The refusal is correct — dropping the row anyway destroyed a running child's checkout on 2026-12-21
— but what was missing is one FACT, not a verb. A person can read their own tmux servers.

**What this is not** — not `--forget`. It kills and deletes what any removal does, and asserts
nothing about whether the child still runs. The harvest is untouched and still will not retire a row
it cannot place. The five gates in
`docs/superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md` are all still open,
and the affected population is still zero rows on this machine.

**Evidence** — four new tests in `src/bin/pmtui/tests/session_ops.rs`
(`a_person_who_names_the_server_can_clear_a_row_nothing_could_place`,
`a_vouch_for_another_server_refuses_here_and_kills_nothing`,
`a_vouch_never_overrules_the_server_a_row_records`,
`a_vouched_socket_answered_by_a_stranger_is_still_refused`) plus
`launched_on_qualifies_remove_and_nothing_else` in `tests/session_cli.rs`. With the one-arm
substitution reverted to `Endpoint::Unknown`, THREE of the five fail — the clearing test, the
wrong-server refusal and the stranger-identity refusal all get the blanket refusal instead, which
names neither server. The two that still pass are the ones that must: the flag's parsing, and
`a_vouch_never_overrules_the_server_a_row_records`, whose row is placed by its own record and so
never reaches the substituted arm. The loss the original refusal prevents is pinned by
`remove_refuses_a_launched_row_that_records_no_server`, which is unchanged and green with the fix
in: without a vouch the row is still refused, nothing is killed, and the row stays.
`cargo build --locked`, `fmt`, `clippy -D warnings`, `cargo test`, `cargo audit`,
`tests/repo_contract_test.sh`, `tests/install_sh_test.sh` and the ignored integration suite all
green.

Also driven over REAL tmux on a scratch socket and a scratch registry, against a hand-written row
with `state: started` and no `socket`: no vouch refuses and keeps the row; `--launched-on` on
`--pause` is exit 2; a vouch naming a server this invocation is not driving takes the ordinary
"runs on tmux server X, not Y" refusal and keeps the row; a vouch naming the driven server answers
`{"state":"done"}`, exit 0, and the row is gone. The dashboard was NOT driven: nothing it draws
changed, and the one behaviour change is reachable only from the CLI.

**Follow-ups** — the backlog row stays open for the verb it names: `--forget`, an abandonment
receipt state, and the refusal of an unsafe manual removal (row 2 of that spec) are untouched. The
dashboard still cannot clear such a row by keypress, by design.

---
<!-- SECTION:FINAL_SUMMARY:END -->
