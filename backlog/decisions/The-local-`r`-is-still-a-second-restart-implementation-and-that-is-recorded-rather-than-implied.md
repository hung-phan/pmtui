---
id: decision-24
title: >-
  The local `r` is still a second restart implementation, and that is recorded
  rather than implied
date: '2027-01-02T10:54:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `session_ops::restart` is what `pmtui session --restart` runs, and therefore what
  a REMOTE row's `r` runs. `App::restart_agent` keeps its own body for a LOCAL row. The doc
  comments, `AGENTS.md` and the commit that claimed "one implementation behind both" were wrong,
  and they now say what is true instead.
- **Evidence** — an independent review grepped it: no `session_ops::restart` call exists in the
  dashboard's local path, and the two had already drifted — the codex refusal reads
  "…; agent left unchanged" locally and "… — not restarted, so the conversation is still in its
  pane" remotely; the local path cycles pmd while the core wakes it; the local path passes
  `claude_home` to the resume probe and the core passes `None`; `start_after_lifecycle_key` skips
  the launch when the pane is already alive and the core launches unconditionally. That is the
  exact failure mode the shared-core rule exists to prevent, caught one commit after it shipped.
- **Rejected** — folding `restart_agent` onto the core in the same breath as the review fixes. It
  is a 153-line method with its own tests pinning the pmd cycle and its status wording, and the
  honest sequence is: stop claiming otherwise, fix the behaviour the review found wrong, then
  unify under its own tests. Also rejected: deleting the claim without recording the drift, which
  would leave the next reader to rediscover it.
- **Consequence** — the next change here folds `restart_agent` onto `session_ops::restart`, with
  the dashboard keeping only `ensure_daemon` for a driven row (which is also how it satisfies the
  core's new "nothing would bring it back" refusal), the status line and the refresh. Until then,
  a fix to one restart path must be applied to both.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

