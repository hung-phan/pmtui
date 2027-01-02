---
id: TASK-36
title: >-
  2026-12-07 — The Tasks board: lanes read most-wanted first, a card names its
  machine and not itself, and the bar stops counting dead panes as work
status: Done
assignee: []
created_date: '2027-01-02T11:01:34Z'
labels:
  - journal
dependencies: []
ordinal: 36000
workflow_history:
  - at: '2027-01-02T11:01:35Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**

- `src/bin/pmtui/mode.rs` — `BoardColumn::ALL` is now `NeedsYou, Working, Autopilot, Pending,
  Paused`. It was `Paused` first.
- `src/bin/pmtui/render/board.rs` — a card's summary row draws `work_summary` or nothing, and takes
  ZERO height when there is none. It used to fall back to the row's label, which its own title bar
  already carries.
- `src/bin/pmtui/display.rs` — `status_category` buckets a row whose terminal is KNOWN gone as idle
  on either machine, not only a remote one. The local arm also requires `agent_working == Some(false)`.
- `src/bin/pmtui/render/board.rs` — a card for a session on another machine NAMES that machine
  (`@devbox`), admitted FIRST on the metadata line, so a narrow card sheds the DIAL and keeps the
  host. Ordering by host needed no code: the lanes filter `App::projects`, which `refresh` has
  already sorted with `row_order`, whose first key is the host — a test pins that property.
- `tests/integration/ui_gallery.rs` — the fixture now launches its panes BEFORE writing its
  registry, and its settle gate reads the state WORD instead of the `○` glyph, which an OFFLINE row
  also draws.
- `docs/SPEC.md` states the lane order, the paging direction, the no-repeated-name rule and the
  card's host. `docs/GUIDE.md` gains a "Reading the TASKS board" section — it had none. `README.md`
  gains "What a session is" and a step-by-step "Connecting a remote host over ssh".
- `scripts/ansi-frame-to-png.py` (new) renders one gallery ANSI frame to a PNG cell by cell, with
  PER-FACE glyph fallback, so the README images are regenerable rather than hand-screenshotted.
  `docs/Sessions.png` and `docs/Tasks.png` regenerated from real frames.
- `Cargo.lock`: `serde_json` 1.0.151 -> 1.0.157. Unrelated to this change — RUSTSEC-2026-0649
  and -0650 were published on 2026-12-06 and failed the `audit` job on this PR.
- Stale doc claims corrected: the child ceiling is 16 and not 5; the lane order in three places; and
  WHICH remote verbs refuse — `r` and `f` are delegated now, `v` refuses and names the host, and
  `g`, `i`, `e`, `w` are not available on a remote row at all (they resolve the selected id against
  THIS machine's registry and answer `<id> is gone from the list`). The first attempt at that last
  correction said "only `v` refuses", which review falsified; see the follow-ups.

**Why**

Using the dashboard against a real fleet of nine paused sessions and one needy one, `2` opened on
`PAUSED 9` with the session asking for a human in the SECOND lane. Reading the regenerated gallery
frame then showed two rows drawing `○ offline` while the status bar said `● 2 running` — the
`Running | Working | Monitoring` arm reads the POSTURE alone, and an agent-loop ledger freezes
`Running` when its pane dies. The host came in on request: *"The UI on task doesn't display useful
information about host … we should sort them by host as well"*.

**Evidence**

- `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (1346 + 1249 + 38, 0 failed), `bash tests/repo_contract_test.sh` — all green.
- `scripts/pmtui-dogfood.sh --size 120x32`, before and after: the same frame went from
  `● 2 running · ○ 8` with two `offline` rows to `● 0 running · ○ 10`.
- `an_offline_row_is_never_counted_as_running` was checked by reverting the `display.rs` arm; it
  fails without it.
- The lane reorder was verified in a live capture: the board opened on `PAUSED 9` before and on
  `NEEDS YOU 1` after.
- The gallery fixture's seeding order was root-caused with a debug dump (names, socket and roots all
  matched; the panes were present the whole run) and fixed; the same capture went from six `offline`
  rows to `● 5 running`. It is why the previous README images showed a fleet with no live agents.
- The card's host was measured against the REAL devbox fleet on a scratch socket and registry,
  read-only. The first version admitted the host last and showed it on the 28-column `NEEDS YOU`
  card while dropping it from every 26-column `PAUSED` card; after the reorder all ten devbox cards
  name `@devbox`. That defect was found by using it, not by a test, and the suite was green both
  times.
- NOT run: `cargo audit`, `tests/coverage_test.sh` (no `rustup`/`llvm-tools-preview` on this
  machine — CI owns both), and the ignored real-tmux suite beyond the UI gallery.
  `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock` fails
  in the full run and passes alone — a pre-existing order-sensitive flake, unrelated to this change.

**Follow-ups**

- **`g`, `i`, `e` and `w` resolve a remote row against the LOCAL registry by id alone.** They answer
  `<id> is gone from the list`, which names the wrong reason — the "A PROMPT IS LOCAL" family
  `AGENTS.md` says has shipped four times. Worse than the message: `refresh` keys its own rows on
  `(host, id)` precisely because two hosts can share an id, so a colliding LOCAL session would have
  ITS goal, directive or model edited from the remote row's selection. That is a wrong-machine
  WRITE, not just a bad status line. Out of scope here; the docs now say the four keys are
  unavailable on a remote row.
- Nothing in the gallery can catch a pane that dies MID-RUN: after the first good refresh the
  key-driven chain never idles again, so a gate placed later is satisfied by the frame already on
  screen. A future state that must be observed mid-run needs a gate that can actually fail.
<!-- SECTION:FINAL_SUMMARY:END -->
