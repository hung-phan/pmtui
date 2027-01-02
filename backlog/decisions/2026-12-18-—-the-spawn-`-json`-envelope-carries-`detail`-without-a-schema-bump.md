---
id: decision-170
title: >-
  2026-12-18 — the spawn `--json` envelope carries `detail`, without a schema
  bump
date: '2027-01-02T10:57:09Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the dispatch/`--cancel` envelope gains `detail`: the exact text the plain line
  appends after ` — ` for `queued` and `in_progress`, built once in `spawn_cli::pending_detail`
  and called by both renderers. Absent is `null`, not an omitted key, because the envelope already
  prints `receipt` and `error` as `null` and a test counts its keys. `schema_version` stays `1`.
- **Evidence** — `render_json` printed only `schema_version`, `request_id`, `state`, `receipt` and
  `error`, so the two causes of `queued` (unclaimed, or every child seat taken) reached only plain
  output, and every shipped skill passes `--json`. The `json_detail_is_the_text_the_plain_line_appends`
  test pins the two renderers to one string.
- **Why no bump** — the field is additive: no existing key changed meaning, and a reader that
  ignores unknown keys is unaffected. And the envelope prints `spawn::SCHEMA_VERSION`, which is ALSO
  the request file's version that `files.rs` requires to equal exactly; bumping it would make the
  dashboard refuse every request an older pmtui wrote. Splitting out an envelope-only constant to
  bump would be churn with no reader that branches on it.
- **Rejected** — omitting the key when there is no detail (`skip_serializing_if`): it would be the
  envelope's only optional key, the same missing-key-on-the-common-case trap the `StatusWork`
  projection was added to fix. Repeating `error.message` in `detail` when an error is set: `error`
  already carries it, structured. Copying the wording into `render_json`: the review's point is that
  two copies drift.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

