---
id: decision-155
title: 2026-12-10 — a pane too large to read says so
date: '2027-01-02T10:56:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — a remote capture past `SSH_ANSWER_MAX` is `Capture::TooLarge`, not
  `Capture::Unreachable`. The slot records `too_large`, and the preview reads `the pane is too large
  to read from its host` in place of both "loading" and the text kept from an older capture. A
  capture that fits, or a refusal, clears it. `gone` and both clocks treat it as `Unreachable` does.
- **Why** — the backlog row "Unreachable cannot say 'too large to read'". An over-bound pane read as
  a host that never answered, or kept drawing its older screen as if live, while it was re-read and
  discarded every `PREVIEW_TTL`.
- **Rejected** — keeping the older text, as a failed read does. A failed read is a blip; an
  over-bound pane is a standing fact about the pane, and old text drawn under it reads as live.
  A larger bound: "a pane capture keeps the listing's bound" already rejects it.
- **Limit** — the over-bound pane is still re-read every `PREVIEW_TTL` while selected, as before.
  `capture` tells the bound from other errors by the error string `ANSWER_TOO_LARGE`; shortcut:
  a typed error from `run_keyed` if a second caller needs the distinction.
- **Evidence** — `an_oversized_capture_is_too_large_rather_than_unreachable` (a stub ssh writing
  past the bound) and `a_remote_pane_too_large_to_read_says_so_over_its_older_text` each fail on a
  revert of their half. A real pmtui on a scratch registry with a stub `ssh` on `PATH` showed the
  message, then the far screen once the stub's capture fit, then the message again.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

