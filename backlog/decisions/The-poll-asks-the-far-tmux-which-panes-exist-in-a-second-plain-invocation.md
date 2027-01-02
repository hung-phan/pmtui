---
id: decision-15
title: The poll asks the far tmux which panes exist, in a second plain invocation
date: '2027-01-02T10:54:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — each poll makes TWO ssh calls over the one held master: the
  `message --list --json` listing (`list_argv`) and `tmux -L <socket> list-sessions -F
  '#{session_name}'` (`panes_argv`). Only a ZERO exit from the second is an answer.
  `HostSnapshot::panes` holds the set (`None` = could not be asked) and is replaced on EVERY
  successful poll; `App::refresh` resolves `None` as PRESENT and writes the result onto each remote
  row's `session_live`. `render::terminal_known_gone` is therefore `!v.session_live` for a remote
  row too, and `remote_view` seeds that field `true` rather than copying the wire's `live`.
- **Evidence** — this retires "NEVER TRUE FOR A REMOTE ROW", which existed because the ONLY signal
  was the listing's `live`, computed from `$TMUX` on the far side and so `false` for every row that
  crossed ssh; reading it told the user's `prototypes` it was offline while it was monitoring and
  mid-turn. The preview's capture was the honest answer but only for the SELECTED row, so an
  unselected remote row whose pane had died sat on "loading from the host…" for as long as it was
  looked at. Verified against the real host: `prototypes` draws `needs you`, and `gpubox` — paused,
  no pane — now reads "no agent running there — press Enter to resume it" instead of "loading".
- **ONE ROUND TRIP WAS THE FIRST DESIGN AND IT COST THREE DEFECTS**, all found by review, none
  visible to a green suite. Appending `list-sessions` to the listing behind a printed marker meant:
  a compound remote line, which needs a POSIX shell — `shq`'s escaping is itself csh-incompatible,
  so `sh -c` does not rescue it and a host whose login shell is tcsh answered `Unmatched` and lost
  EVERY row; the exit status of `a; b && { c; }` is the GROUP's, so a host with no `pmtui` exited 0
  and `short_error`'s `command not found` — the one thing the host column exists to show — was
  discarded; and a protocol separator sharing stdout with AGENT-AUTHORED session names and prose,
  which let a far agent name a session after the marker and truncate the listing. A second
  invocation over the held master is about 0.10s against a 2s poll: the handshake is the expensive
  part and `multiplex` already paid it, so the optimisation bought nothing and cost all three.
- **FOUR PLACES REFUSE TO TURN SILENCE INTO "EVERY PANE IS DEAD"**, which is the whole safety
  argument. Only a zero exit is an answer. `refresh` resolves an unknown set as present.
  `remote_view` defaults the field to present, so a remote view built anywhere but `refresh` cannot
  read as dead. And a set that matches NONE of that host's sessions is DISCARDED: ten sessions do
  not die at once, so a set naming none of them means the question went elsewhere — a `socket`
  mistyped in the hand-edited `pmtui.json` that happens to have a live server of its own, or a
  `tmux` that printed something else. Its cost is one real case: the LAST live session on a host
  dying reads as not known until another appears.
- **Rejected** — KEEPING the last pane set when a poll could not ask. That was the first cut and the
  safety direction is backwards: the rows are replaced every poll and the kept set is not, so a
  session that appeared since is absent from it and reads `offline` — the exact bug class this
  module has shipped twice. `unwrap_or(true)` is where the caution belongs. Also rejected: trusting
  a non-zero tmux exit as "no server, so every pane is gone" — true in principle, indistinguishable
  in practice from "tmux is not installed" or "ssh could not get there".
- **Consequence** — `display::status_category` gained a remote arm for a known-gone terminal: the
  header counted such a row `● running` while the row drew `○ offline`, because the arms below read
  a posture the FAR ledger froze and a turn-end signal that is `None` for every remote row. A local
  row keeps its own rule, since a missing local pane already arrives as
  `agent_working == Some(false)`. RECORDED NOT FIXED: the pairing is NAME-based — `refresh` computes
  `tmux::session_name` locally and compares it to names the far tmux printed. It round-trips today
  (both sides hash the stored root and sanitise identically), but any future change to
  `session_names.rs` becomes a fleet-wide false `offline` against a host that has not upgraded. The
  skew-proof form is for the far host to report its own name through `SessionSummary`'s one
  constructor, treating an absent field as not known.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

