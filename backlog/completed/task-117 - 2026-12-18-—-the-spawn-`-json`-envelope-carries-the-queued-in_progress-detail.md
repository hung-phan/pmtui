---
id: TASK-117
title: >-
  2026-12-18 — the spawn `--json` envelope carries the queued / in_progress
  detail
status: Done
assignee: []
created_date: '2027-01-02T11:02:55Z'
labels:
  - journal
dependencies: []
ordinal: 117000
workflow_history:
  - at: '2027-01-02T11:02:56Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/spawn_cli.rs`: the dispatch/`--cancel` JSON envelope gains a
`detail` key (always present, `null` unless `queued` or `in_progress` with no error). The text comes
from one new function, `pending_detail`, which `render_plain` now calls too; the plain wording is
byte-identical. `docs/INTERFACES.md` documents the six-key envelope. `schema_version` stays `1`.

**Why** — a review confirmed that only the plain line said WHY a request was queued (unclaimed, or
waiting for a free child seat) or in progress, and every shipped skill passes `--json`, so no agent
ever read either cause.

**Evidence** — new tests `json_queued_detail_names_both_causes_and_the_request_id`,
`json_in_progress_detail_says_the_child_is_still_being_created`,
`json_detail_is_the_text_the_plain_line_appends`; the envelope key-count test now expects 6.
`cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test` pass (one first-run flake in `remote::tests::fleet::a_read_inside_its_deadline_answers`, unrelated, passed on rerun); `tests/repo_contract_test.sh` ok. The ignored tmux suite, coverage and audit
were not run for this change.

**Follow-ups** — the skills could tell an agent to read `detail`; skill files were out of scope.
<!-- SECTION:FINAL_SUMMARY:END -->
