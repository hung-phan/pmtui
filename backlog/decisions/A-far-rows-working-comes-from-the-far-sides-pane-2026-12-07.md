---
id: decision-88
title: A far row's working comes from the far side's pane (2026-12-07)
date: '2027-01-02T10:55:36Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `message --list` builds its tmux driver from `$TMUX` OR, failing that,
  `DEFAULT_SOCKET`, and classifies each live session's own pane to fill `working`. Only `Busy` is
  evidence of work; an idle-looking pane stays `null`; a pane that is gone is `false`.
- **Evidence** — reported by a human: "when it was executing sth, i don't see green status".
  Measured on their own devbox session mid-turn — the wire said `state=fresh`, `live=false`,
  `working=null`, while the pane plainly showed `Bloviating... (28s)`. TWO independent reasons, and
  both had to go: the session has no `.project-state` directory AT ALL (pmd never drove it, so the
  engine hook's turn-end signal file does not exist and `working` can only ever be `null`), and the
  listing had NO DRIVER over ssh because it read `$TMUX`, which `batch()`'s ssh never sets. So
  neither source could answer, and `display::status_category`'s remote arm — correctly — refuses to
  draw the loud glyph on "not known".
- **IT COSTS NO EXTRA ssh.** The far host is where the pane is local, so the classification rides
  the ONE listing call the poll already makes. Fixing it on the near side would have meant a
  capture per row per poll over the wire, which is the thing `src/remote/` exists to avoid.
- **ONE CAPTURE WAS NOT ENOUGH, AND THAT SHIPPED BROKEN IN v0.3.7.** The human reported the glyph
  still wrong after the fix, and they were right: CLAUDE KEEPS ITS COMPOSER BOX ON SCREEN FOR THE
  WHOLE TURN, so `classify_pane_styled` reads a STREAMING claude pane as Idle. "Only Busy counts"
  is therefore correct for codex, which paints an explicit banner, and useless for claude — the
  engine the bug was reported against. What separates streaming from idle is MOVEMENT above the
  prompt row, so the listing takes TWO captures `ACTIVITY_RECHECK` apart and reports `true` when
  `idle_fingerprint` moved. That function hashes only above the last prompt row, so the composer
  and the footer's own clock and context counter cannot fake work. ONE SLEEP FOR THE WHOLE FLEET,
  not one per row. Verified on a real claude session: `true` while it worked, `null` when idle.
  A fixture that cleared and redrew gave a FALSE POSITIVE, and it was the FIXTURE — every frame
  entered scrollback, so the capture genuinely moved; a real TUI redraws in place.
- **ONLY `Busy` COUNTS FOR A SINGLE CAPTURE, and the asymmetry is the rule.** A single capture cannot confirm idle —
  claude leaves its bare prompt visible through a silent tool call, which is why the dashboard
  needs two byte-stable captures — so reading one quiet frame as `false` would be the mirror of the
  defect `status_category` already carries a warning about, where "not known" was read as running
  and stamped the loud glyph on a pane dead for an hour. `merge_activity`'s
  `IdleUnconfirmed => Some(true)` is therefore WRONG here and is not reused: it is sound only with
  the dashboard's stability gate behind it.
- **Rejected: adding `--socket` to `message --list`** — for a reason this entry first OVERSTATED,
  and review corrected on both counts. An un-upgraded far pmtui answers exit 2, which makes
  `fetch_document` return `Err`; the poll then sets `slot.error` and LEAVES `slot.sessions` in
  place, so that host's rows FREEZE and go `stale` rather than vanishing — they only empty on a
  cold start that never listed successfully. Nor is it silent: `HostSnapshot::trouble` puts the far
  side's own usage error on the status line. So the consequence was real but smaller than written.
- **AND THE SKEW-FREE FORM WAS NOT `--socket` AT ALL.** An `env PMTUI_SOCKET=<socket>` prefix on
  `list_argv` has ZERO skew — an older build ignores an unknown variable — and `serve_argv` already
  prefixes `env` inside `batch`, so the pattern exists. Until that lands, a host whose pmd owns a
  non-default socket still reads `working: null` while the SAME dashboard's `capture_argv` reaches
  the right server, which is an inconsistency worth naming rather than leaving as "exactly as well
  off as before".
- **A CORPSE IS NOT LIVE, and leaving that out reintroduced the exact false green this file warns
  about.** The first cut computed `live` from `is_alive` alone. Under `remain-on-exit` a pane whose
  process has exited still LISTS and still shows its last frame, so a capture reads Busy, and
  nothing ages `working` out — the row would draw the loud glyph on a dead process indefinitely.
  `Driver::pane_dead` says so in its own doc: consult it BEFORE trusting a capture. `live` now
  takes both, mirroring `App::refresh`, and `FakePane::corpse` pins it.
- **A FROZEN MARKER MUST NOT OUTRANK A WORKING PANE,** or the reported bug survives in another
  shape: `status_category` tests `needs_attention()` BEFORE the Standard arm, so a far session
  genuinely mid-turn but holding a stale `needs-you.json` renders `needs you`, never goes green,
  and is counted on its header as needing a human it does not need. `run_list` applies the same
  correction `refresh` does. Found by review; the measured session was `fresh`, which is why the
  first fix looked complete.
- **THE COST IS NOT ONLY "no extra ssh".** One capture is ~14ms, so a 10-session fleet adds ~0.14s
  to a `--list` that already runs ~20 execs — an agent calling it once per wake will not notice.
  But the POLL runs every 2s per host for ever, whether anyone is looking, so a 10-session host now
  carries ~5 extra tmux execs a second per watching dashboard. New load on a host that runs pmd and
  sessions but no dashboard of its own.
- **AND `attached` NOW CROSSES ssh,** which was always false before. That makes `f`'s attach
  refusal work for a remote row (an improvement) and makes its BUSY refusal reachable locally
  rather than delegated — including when the far claude box holds a human's unsent draft, which
  `claude_draft_in_box` reads as Busy. `fork_refusal`'s own comment says "BUSY MEANS THE HOST SAID
  SO", and the host now does say so, so the behaviour is what that comment specifies; it had simply
  been unreachable. `SessionSummary::attached`'s doc, which said a remote row never shows the
  chip, is no longer true.
- **AND A STALE GREEN COULD OUTLIVE AN OUTAGE — FIXED (2026-12-08).** `HostSnapshot` keeps a failed
  poll's sessions by design, `refresh` rebuilds remote views from that kept listing every tick, and
  `remote_view` copies `working` verbatim — so a host that became unreachable mid-turn kept its
  loud glyph for the whole outage, qualified only by the `stale` chip, which is the first thing a
  narrow terminal truncates. `refresh` now drops `agent_working` to `None` when
  `HostSnapshot::is_stale`. `None` IS THE ANSWER, not `false`: not known is neither idle nor dead,
  and `session_live` keeps its safe-side seed, so this does not call the row offline — the same
  distinction the four "silence is not death" guards rest on. The boundary is `STALE_AFTER`, so a
  kept answer is trusted exactly as long as the status line does not yet say `stale`. Within a
  REACHABLE host the transition was always clean: the far `run_list` recomputes from scratch and
  the row leaves the running bucket inside one `POLL_INTERVAL`.
- **Verified over real ssh**, laptop to devbox, against real tmux: a busy pane reports
  `live=true working=true` where the installed build could only say `working=null`; an idle pane
  reports `working=null`; and the two halves of the fix are pinned by separate tests, each checked
  by reverting its own half.
- **Consequence** — `live` on the wire is now usually correct, which is NOT licence to read it:
  `remote_view` still seeds `session_live: true` and ignores it, and that guard is what stops ssh
  silence being read as death.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

