---
id: decision-6
title: A row is named by `(host, id)`, never by its id alone
date: '2027-01-02T10:54:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `RowKey = (Option<String>, String)`, and it is the only way to name a row.
  `delegate_for_id`, `UiMode::Confirming`, `UiMode::Renaming`, `UiMode::EditingCadence`,
  `ConfirmTarget::Remote`, `remove_project`, `restart_agent`, `select_project_index`,
  `confirm_row_is_driven`, `SwitchItem`, the board's click targets, the quick-switcher's commit,
  `message_drafts`, `needy_notified` and `PreviewCapture` all carry it; the create form's prefill
  takes only a LOCAL selection. `refresh` already kept the selection this way, and
  `select_project_index` — the function a click and a switch actually commit through — did NOT.
- **THE DESTRUCTIVE ONE WAS `delegate_for_id`, and the first draft of this change stopped one
  function short of it.** It took an id, and `row_order` leads with `a.host.cmp(&b.host)` where
  `None < Some(_)`, so on a collision it found the LOCAL row every time — never intermittently —
  read `host: None`, and answered "not remote" with no status at all. Every delegated verb then ran
  its LOCAL path: `p` paused the namesake and killed its agent, `R` restarted it, `m` and `c` wrote
  its `config.json` and `control.json`, `--answer` and `Enter`-on-paused and `f` did nothing
  silently, and `d` purged the namesake's `.project-state/sessions/<seg>/`, deleted its resume
  marker and dropped it from this registry — while the remote session went untouched and its row
  stayed on screen. Unrecoverable local state loss with no warning. `confirm_target` KNEW the host
  and `UiMode::Confirming` discarded it, so the action re-derived it from the id; `SendTarget`
  carries a host for exactly this reason. Live on this machine, where `personal-wiki` exists both
  locally and on the devbox. `a_delegated_verb_on_a_collision_reaches_the_host_and_not_the_namesake`
  reports `status: "ready"` and a `false` return with the pair reverted.
- **Evidence** — an id is unique within ONE registry, and a remote row brings its own, so
  `position(|v| v.id == id)` took the FIRST match — the local row on a collision. Live on this
  machine: `personal-wiki` exists locally AND on the devbox. Consequences, in order of how quietly
  they happened:
  - `preview_capture` was keyed by id alone, so two rows sharing one shared the entry and a LOCAL
    pane's text could be served as the remote row's preview. For a local-vs-remote collision this
    still needs a local entry to produce the view that stamps the cache; between TWO REMOTE HOSTS it
    needs none at all, which is the sharper statement and also the case `host_of` gets actively
    wrong.
  - `open_board_session` selected the local row when a remote CARD was clicked, so the next verb
    acted on a session the human had not picked.
  - `choose_switch_result` did the same from `/`, and `begin_switcher` labelled the remote row with
    the LOCAL namesake's directory — the one column that tells two same-named sessions apart, saying
    the wrong thing about the one you were about to choose.
  - `begin_task_create` seeded the create form's engine, worker model and DIRECTORY from the local
    namesake. Visible before submit, so the least harmful of the five.
- **`agent_pane_fit` NEEDED NO CHANGE, and the review's list said it did.** `fit_agent_pane` is only
  called inside the `loop_entry` arm, which the previous change gated on `v.host.is_none()`, so its
  key can only ever hold local ids — and those are unique within one registry. Adding a host there
  would have been dead complexity defended by a comment nobody could falsify. Checked the one caller
  rather than implementing the list as handed over.
- **AND A FIFTH REVIEW FOUND THE ENUM ITSELF HALF-DONE.** `delegate_for_id` built its status from
  the far `detail` and then returned `Sent` WITHOUT EVER READING THE EXIT CODE. Exit 3 is the far
  registry lease contended — "ask again under the SAME arguments; nothing was written" — and 1, an
  older pmtui's 2 and ssh's own 255 did not do the verb either; all four read as "removed", so
  `remove_project` discarded the row's unsent draft under a status line saying the removal had not
  happened. `Sent` is gated on `Some(0)` now, which is what `deliver_remote` five lines away had
  always done ("saying 'sent' for a refused send is the one outcome that must never happen here").
  It was the ONE remote caller not following that rule. The hole affected every delegated verb;
  `d` is only where it currently cost something, so any future post-delivery cleanup elsewhere
  would have inherited it silently. `a_far_side_failure_keeps_the_draft_it_did_not_deliver` uses a
  stub ssh that answers a well-formed document and exits 3.
- **`pending_fork` HAD THE SAME NO-KEY SHAPE as `pending_attach_loop`**, and it carries the row
  now. `f` queues, the next frame draws "forking", `run_pending_fork` runs it — a whole frame for
  `refresh` to clamp the selection onto a namesake on the other machine. There is deliberately no
  production `fork_selected` any more: reading the selection in the action IS the bug, and the
  surviving `fork_selected` is `#[cfg(test)]`.
- **THE REVIEW'S DIRECTION FOR THAT ONE WAS WRONG, and checking beat accepting it.** It described a
  queued REMOTE row drifting onto the local namesake and forking THIS machine. But `request_fork`
  delegates a remote row IMMEDIATELY and never queues it, so `pending_fork` only ever holds a local
  row — the reachable path is the mirror: queued LOCAL, selection lands on the remote namesake, and
  the fork is sent to the FAR host under a gesture aimed at this one. Confirmed by revert, which
  delegated `--fork` to devbox. The fix closes both directions; the test pins the reachable one and
  says so.
- **`Binding::applies` said "Only consulted for `Scope::Normal`" and that was false** —
  `scope_chips` consults it for `Scope::Board` too, which is the line the Board `v` fix rests on.
  A doc that denies the mechanism its own fix depends on is how the next change reverts it.
- **Checked and NOT changed, from the same review:** every `Refused` site sits above the
  `Command::new`, so nothing was attempted either side; `restart_agent`'s `initial_message_retries`
  and pmd cycle sit BELOW its remote return, so a far-side failure costs nothing locally;
  `tidy_empty_state_dirs` is in `session_ops` and correctly runs only on the local path; no twin
  pending field re-resolves a row (`pending_remote_attach` carries built argv, `pending_send` a
  `SendTarget`, `pending_chat`/`pending_create_chat` their own labels); and of the five local-only
  verbs only `v` has a binding outside `Scope::Normal` — all 82 bindings were enumerated.
- **Rejected** — making `ProjectView::id` carry the host, or interning a composite id string. Both
  would put the host into every log line, status message and file path that an id reaches, and the
  id is what the far machine knows the session as. The pair stays a pair.
- **AND THE WARNING WAS SILENCED BY THE SAME DEFECT.** `host_of` resolved the dialog's host chip by
  id, so a delete confirmation for the devbox row rendered `Delete personal-wiki?` with NO machine
  named — reading identically to a local delete, which is the one moment a human most needs the
  host. `confirm_row_is_driven` had it too, so the restart dialog promised a pmd cycle from the
  LOCAL row's mode and tier. Both take the pair now. `host_of` survived the first cut for the two
  overlays whose mode carried no host (`Renaming`, `EditingCadence`), since passing them
  `(None, id)` would have dropped the chip from a legitimate remote rename. Once those modes
  gained a host (below), its only callers left were `g` and `i`, which REFUSE a remote row — so it
  could only ever return `None`, and it is DELETED rather than kept as a lookup with a shortcut
  comment defending it. The two call sites pass `None` and say why.
- **`select_project_index` WAS ALREADY REACHABLE — `j`/`k` reach it through `move_sel`**, so the
  claim that this change exposed it was wrong. It compared ids alone, so moving between two
  machines' rows of one name read as "unchanged" and `reset_selection_context` never ran — the
  previous row's `detail_scroll`, its `detail_max` and an auto-open armed on it all carried over,
  for anyone who pressed `j` across the section boundary. `PreviewCapture.host` therefore
  stays LOAD-BEARING: it is what kept the stale scroll from also serving the previous machine's
  transcript, and both keys are needed.
- **THE FIRST FIX OF THIS ENTRY WAS ITSELF INCOMPLETE, and review reproduced the data loss on it.**
  `delegate_for_id` answered `false` for "no such row" exactly as for "this row is local", and
  `remove_project` reads `false` as "do it here" — so a far row that left the listing between the
  confirmation and `y` sent `d` down the LOCAL path with the REMOTE id, and `session_ops::remove`
  found the namesake in this registry and purged it. Only a local registry ENTRY is needed, not a
  local row: that function reads the registry, not `App::projects`. The status line said
  `removed alpha`, indistinguishable from a successful delegation. A remote key with no row now
  returns `true` with "gone from <host>'s list", which leaves `(None, id)` untouched so every local
  path is unaffected. `a_remote_row_that_left_the_listing_never_falls_back_to_the_namesake` holds it.
- **AND THE THIRD REVIEW FOUND THE SAME CLASS ONE LAYER UP, IN `R` AND `c`.** `UiMode::Renaming`
  and `UiMode::EditingCadence` carried no host, so `submit_rename` and `submit_cadence_edit`
  re-read `self.selected_view()` to decide whether to delegate — and `refresh` runs on every idle
  tick while a prompt is open, CLAMPING the selection onto a neighbour when the far row leaves the
  listing (`app/refresh.rs`). The local namesake sorts immediately before the remote one, so the
  clamp lands on it: `Registry::update` then renamed THIS machine's session under the remote id,
  and the cadence write materialised a `.project-state/sessions/<local-seg>/control.json` for a
  session the human never touched. Reproduced as `renamed alpha to ZZDRIFTED`. Both modes now
  carry `host: Option<String>` and the submit delegates on the host THE PROMPT CAPTURED — the same
  separation `UiMode::Confirming` already has, and the reason `SendTarget` has always had one.
  `a_prompt_opened_on_a_remote_row_never_writes_this_machine_when_the_selection_drifts` loops over
  both verbs, replaces `App::projects` with only the namesake while the field is open, and asserts
  the local entry is untouched.
- **THE SWITCHER NAMES THE MACHINE TOO.** `SwitchItem` already carried the host for the commit, but
  the result row drew only `label · id · root`, so two machines' rows of one name read as two
  identical lines at the moment of choosing between them. `render::host_chip` is reserved out of
  the row BEFORE the root (the root is the long field and yields), the same discipline
  `group_header` uses for its needy count. AGENTS' "an overlay that acts on a session names its
  host" covers this overlay; it was the one that did not.
- **FOUR MORE SITES CAME OUT OF THE SAME REVIEW**, and none was a selection: the composer band
  re-looked-up its label and chip by id while `SendTarget` already carried the host (it now reads the
  target); `message_drafts` was keyed by id, so a draft written for one machine opened in a send
  aimed at the other and closing the remote row discarded the local namesake's text;
  `needy_notified` was keyed by id, so a local needy row SWALLOWED the devbox row's escalation
  entirely — a notification nobody ever saw; and `host_of_row` re-derived a host the mode already
  held, returning `None` for a vanished row and so dropping the chip at the exact moment the race
  above needed it. It is deleted; the overlay reads `host` from the mode.
- **AND A FOURTH REVIEW FOUND THREE MORE, ONE OF THEM CREATED BY THE SECOND FIX.** Making
  `delegate_for_id` answer `true` for a remote key with no row stopped `d` purging the namesake,
  but `remove_project` reads that one `true` as "it was removed" and runs the whole delegated
  branch — which DISCARDS the row's unsent composer draft. So a far row that merely left one poll
  deleted prose the human had typed, under a status line saying nothing happened; against AGENTS'
  "drafts clear only after successful delivery or removal". The answer is `Delegation`, a THREE-way
  outcome: `Local` (do it here), `Sent` (it reached the host), `Refused` (a remote row, nothing
  attempted — no row, host unconfigured, or host silent). Collapsing `Local` with `Refused` caused
  the first bug and collapsing `Sent` with `Refused` caused this one, which is the argument for
  three arms rather than a second bool. Every other caller asks `is_remote()`.
- **A QUEUED ATTACH LOCKED WHATEVER WAS SELECTED WHEN IT DRAINED.** `pending_attach_loop` carried
  only the tmux pane name, and `pending_attach_context` re-derived the `ProjectPaths` from
  `selected_view()` plus an id-only registry lookup — a frame later, because
  `drain_armed_first_chat` queues from inside `refresh` and `drain_events` runs before
  `drain_terminal_requests`. One `j`, or a `refresh` clamp, and the attach took the LOCAL
  NAMESAKE's `input.lock` and wrote its attach-intent marker while handing the terminal to the
  queued pane: the pane the human was typing in was left UNLOCKED for pmd, which is the one
  invariant AGENTS calls absolute. It also deferred an idle session's wakes, and for a drifted-to
  row with no local entry it dropped the attach entirely while blaming a row never involved. The
  field is `(id, session)` now — `pending_create_chat` beside it already carried its own label for
  this reason. PRE-EXISTING, not introduced here; the existing test
  `attach_requests_resolve_the_selected_registry_entry_and_report_missing_rows` CODIFIED the old
  behaviour in its name, and is rewritten rather than kept.
- **The Board keybar kept `v Audit` on a remote row.** The Normal-scope `v` moved to
  `Applies::LocalAutopilot` in the previous change and the Board-scope one did not, so the Board
  bar published a clickable chip for a key that can only refuse. The existing pin reads only the
  NORMAL bar. Both are `LocalAutopilot` now.
- **`submit_answer` is the prompt that still reads the selection, and it is deliberate.** It takes
  the id, host, stop and mode from ONE `selected_view()` read so they cannot name different
  machines, but it then called `delegate_if_remote`, which reads the selection AGAIN — a fourth
  read. It delegates on the captured pair now. The residual exposure is the stop id, and that is a
  real inconsistency worth naming: `src/job_engine/marker.rs` mints `stop-{project_id}-{i}-{gen}-
  {now}` with NO uuid while `stops.rs` includes one, and `project_id` is identical on both machines
  in a collision — so two namesakes blocking in the same second at the same generation and index
  mint the same stop id. NOT FIXED HERE: the id format is persisted and matched in the ledger, so
  changing it needs its own change with migration evidence.
- **Rejected: widening `UiMode::Answering` to carry `(host, id)`** like `Renaming` and
  `EditingCadence`. The one-read capture plus the captured-pair delegation closes the same hole for
  one line instead of a mode change and ~30 test call sites, and the stop-id guard it rests on is
  the thing actually worth fixing.
- **Rejected: a comment explaining why `create.rs` and `forking.rs` are safe.** Review found their
  comments claimed "the row is necessarily local", which is true of the ID but says nothing about a
  remote NAMESAKE sorting ahead of it — they were safe only because `row_groups` emits this machine
  first. Both now say `view.host.is_none() && view.id == id`, which is shorter than the comment and
  survives a future "group by host" preference.
- **Consequence** — `RowKey` exists because clippy refused the bare tuple in `board_hits`
  ("very complex type"), and the alias is better: it gives the concept one name and one place to
  explain why an id alone is not an address. SIX tests in `src/bin/pmtui/tests/remote_gates.rs` pin
  the family — the delegated verb, the vanished remote row, the drifting prompt, the draft and the
  escalation, the click and the switch, and the create prefill with the capture cache — plus
  `two_machines_sharing_one_id_are_told_apart_by_their_chip` in `tests/switcher.rs`. EACH was
  checked by reverting its own production change. Three of those
  assertions were VACUOUS in the first draft — the switcher's root (every root is empty under
  `app_with`'s `/nonexistent` registry), the create form's dir (it defaults to the cwd, not empty)
  and the capture cache (a hand-written `depth: 0` never matches a geometry-derived key). Each was
  caught by reverting the production change and watching the test pass anyway.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

