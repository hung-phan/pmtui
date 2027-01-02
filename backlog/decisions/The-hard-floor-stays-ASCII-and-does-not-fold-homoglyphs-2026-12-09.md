---
id: decision-36
title: The hard floor stays ASCII, and does not fold homoglyphs (2026-12-09)
date: '2027-01-02T10:54:40Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "The decider boundary" group in `docs/decisions.md`.

- **Decision** — NO NFKC folding, and no case folding beyond `to_ascii_lowercase`. The floor matches
  an ASCII English marker list against ASCII segments. A Cyrillic or full-width spelling
  (`pаssword` with Cyrillic letters, a full-width spelling) will never hit, and that is accepted.
- **Evidence** — the floor is a HEURISTIC NET FOR HONEST TEXT, not an access control, and its own
  module doc says the direction it fails in: "Over-triggering here costs one escalation to a human,
  which is the direction this floor is supposed to fail in." `classify_dialog` reads a PANE CAPTURE
  — text drawn by the agent's own harness or by a tool it ran — so an agent that wanted to avoid the
  floor would simply phrase the question without the marker. Homoglyphs are not the cheap path, so
  folding them buys nothing against anyone who is actually trying.
- **And a miss is not an approval.** It degrades to the read-only decider, which is itself bounded:
  its verdict is an INDEX into the harness's own options, supervisor-authored text is rejected on
  any control byte, and every failure returns `Err(Refusal)` and escalates. So the cost of a missed
  marker is "an LLM looked at it first", not "it was approved".
- **Rejected** — adding `unicode-normalization`. The crate carries `unicode-segmentation` and
  `unicode-width` and NO normalization crate, so this is a new dependency bought for a threat the
  design does not have. Folding would also change what ordinary text matches, which is a real
  behaviour change with no evidence behind it.
- **Kept, by contrast** — stripping invisible characters, which is a different case and was done:
  those hide an ASCII marker from an ASCII list in text a human cannot see, with no second spelling
  involved. See "an invisible character does not break a marker", below.
- **Consequence** — the rustdoc on `segments` states the ASCII-only property, so a reader auditing
  the floor is not left to infer it. A marker wrapped across two pane rows stays invisible too, for
  an unrelated structural reason, and keeps its own row.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

