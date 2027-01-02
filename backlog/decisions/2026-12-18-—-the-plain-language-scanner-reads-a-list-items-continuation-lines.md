---
id: decision-171
title: 2026-12-18 — the plain-language scanner reads a list item's continuation lines
date: '2027-01-02T10:57:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `prose_chunks` tells an indented code block from a list item's continuation by
  indent relative to the open item's text, rather than skipping every line indented four spaces or
  more. A list closes at an unindented line after a blank one. The module's `shortcut:` note is
  rewritten to state the new limit: it does not parse Markdown fully, and wants upgrading if a skill
  ever nests a list inside a block quote, or an indented code block inside a list.
- **Why** — the old rule held only the bulk of the prose, and the gap was not hypothetical. The
  `done`-arm instructions added to `skills/pmtui-spawn/SKILL.md` on 2026-12-17 sit on five-space
  continuation lines inside a numbered item, so ASD-STE100 was enforced against them by nobody,
  while the decision entry for that change claimed the linter held the section. Found by an
  independent review of that very commit.
- **Evidence** — an independent checker reimplemented both the old and the new `prose_chunks` and
  diffed their output over all six shipped skills: the scanner now reads strictly more
  (`pmtui-spawn` 38 → 44 chunks and 1050 → 1224 words, the coordinator 1187 → 1224, the other four
  unchanged), and every one of the nine newly-seen chunks is prose from the step-4 `done` arm and
  its siblings, with no code. Indented code is still skipped: a block nested four columns past a
  `1. ` item's text and one past a `- ` item were both skipped, as was a fenced block inside an
  item. A four-space block inside a `3. ` item IS scanned, which is correct — CommonMark needs
  seven columns there, so that line is a continuation paragraph rather than code. Zero over-length
  sentences and zero em-dash chunks before and after, so the wider scan found no existing
  violations. Two tests pin it, both red against the old scanner.
- **Consequence** — the ASD-STE100 claim in the 2026-12-17 entries is now true of the continuation
  lines as well, not only of the standalone sections.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

