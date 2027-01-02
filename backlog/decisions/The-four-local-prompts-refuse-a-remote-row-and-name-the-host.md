---
id: decision-7
title: The four local prompts refuse a remote row, and name the host
date: '2027-01-02T10:54:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `selected_brief` (`g`), `selected_directive` (`i`) and `begin_model_pick` (`e`/`w`)
  each call `refuse_if_remote` before anything else, so the refusal names the host and points at
  `Enter` or at running pmtui over there.
- **Evidence** — THIS IS A WRONG-MACHINE WRITE, not a bad status line, and the repo already wrote
  down the premise: `refresh` keys the selection on `(host, id)` with the comment *"Two hosts can
  hold a session with the same id … following the id alone could land the cursor on a different
  machine's session"*. All three helpers then looked the session up by `p.id == id` against THIS
  machine's registry. With no local namesake the human saw `<id> is gone from the list`, which names
  the wrong reason; WITH one, the overlay opened on the local session and a save wrote its
  `brief.md`, `directive.md` or `config.json` from the remote row's selection. Proven rather than
  argued: `a_local_session_sharing_the_remote_rows_id_is_not_edited_instead` seeds a local `alpha`
  beside the remote `alpha`, and with the gates reverted the status is `ready` — the goal overlay
  OPENED on the namesake.
- **`AGENTS.md` ASKED FOR THIS** — "NOT the model picker — `e`/`w` read the LOCAL registry and
  refuse a remote row before it opens, which is the 'a prompt is local' family, so fix that gate
  before adding the chip there." So the behaviour was already decided and only the gate was missing.
  That is the OVERLAY bullet; the "FOUR bugs of exactly that shape have shipped" sentence is in a
  DIFFERENT bullet and a different failure mode — those four defeated a DELEGATING submit with a
  local lookup, and these five have no delegation to defeat. The first draft of this entry merged
  the two.
- **AND IT CORRECTS AN EARLIER ENTRY OF THIS LOG.** The entry above ("AN OVERLAY THAT ACTS ON A
  SESSION NAMES ITS HOST") states in the present tense that "`begin_model_pick` reads the LOCAL
  registry and refuses a remote row before the picker opens". That was NOT true when written and is
  true only now. This log is append-only, so it is said here rather than there.
- **THE REFUSAL TAKES A NOUN, and the first draft handed it a sentence.** `refusal` formats
  `"{what} belongs to {host} — …"`, while `what` on these helpers is the fragment their other
  messages use ("g edits a session's goal"), so the live fleet printed "i sets a session's directive
  belongs to devbox". Caught by pressing the key on a real remote row, not by the suite — the test
  asserted only that the host was NAMED, which the broken fragment satisfied, and now asserts the
  whole phrase. `refuse_if_remote` still does not say in its own signature that it wants a noun
  phrase, which is why the next gate will reach for `what` again.
- **THREE HELPERS, FOUR KEYS** — the first attempt gated `selected_brief` and `begin_model_pick` and
  was INCOMPLETE: `i` does not go through `selected_brief`, it has its own copy in
  `selected_directive`. The test caught it; a gate per key would have missed it, and a gate per
  helper is what the shape actually needs.
- **Rejected** — delegating these the way `p`, `d`, `R`, `m`, `c`, `s`, `r` and `f` are. There is no
  `pmtui session` verb for a goal, a directive or a model, so delegation would mean designing three
  new ones; and `AGENTS.md` already chose refusal for `e`/`w`. Refusal is also honest: the far
  dashboard owns those files.
- **THE PREVIEW WAS THE WORST SITE AND HAS NO KEY.** `render_preview` ran the same id-only lookup,
  so a namesake made the frame read the LOCAL marker, ledger and checkpoint, draw the LOCAL pane's
  transcript under a head chipped `@devbox`, and `fit_agent_pane` RESIZE that session's tmux window
  (flipping it to `window-size manual`, the hazard `attach_argv` exists to undo). `j`/`k` or a click
  is enough, so no gate in an action could catch it; it is gated on `v.host.is_none()` at the
  lookup. LIVE, not hypothetical: `personal-wiki` exists on this machine AND on the devbox, both
  `agent_loop`. Both are Standard today, so `g`/`i`/`e` hit their dial refusal first — but `w` has
  NO tier gate, so `w` on that remote row was rewriting the local session's `worker_model`.
  PROVEN IN A TEST, NOT ON THAT PAIR: driving the real fleet with both rows present showed the same
  frame either way, because the devbox `personal-wiki` does not arrive as `Mode::AgentLoop` in the
  view, so `loop_entry` was `None` regardless. The reproduction is
  `the_preview_of_a_remote_row_ignores_a_local_namesake`, which seeds the local session's
  `needs-you.json` with a sentinel status: with the gate reverted the frame draws
  `current  LOCAL-NAMESAKE-MARKER` under a head chipped `@devbox`. The FIRST version of that test
  asserted the remote arm's wording instead and passed with the gate reverted — `preview_log_source`
  reaches the same "no agent running there" for a dead local pane.
- **THE CHIPS WOULD HAVE LIED.** Four of these keys published a chip on a remote row and now always
  refuse, and `w` published on EVERY remote row at every tier — a clickable promise, which
  `Applies`'s own doc forbids. `Applies::LocalAutopilot` and `LocalAgentLoop` are new variants
  rather than a conjunct on the shared ones BECAUSE `c` and `r` share those and ARE delegated: a
  blanket gate would have hidden two working chips. `v` had the same defect before this change and
  is fixed with them.
- **Consequence** — `g` and `i` still refuse an UNDRIVEN row FIRST, which is why both new tests set
  the remote row to Autopilot: on Standard the dial's refusal fires before the host's and the
  registry lookup is never reached. `e`'s gate sits ABOVE its dial check (it reads the tier from the
  local `config.json`), so a remote STANDARD row answers "why not here?" two different ways: `e`/`w`
  name the host, `g`/`i`/`c` name the dial. Not uniform, and not worth forcing.
- **STILL OPEN at the time of this entry, same family** — `begin_task_create`, `open_board_session`,
  `choose_switch_result`, the switcher's label and `preview_capture`. All of them are closed by the
  next entry; `agent_pane_fit` turned out to need nothing. See "A row is named by `(host, id)`".
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

