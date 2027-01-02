---
id: decision-312
title: 2026-12-31 — a skill's examples are tested against the parser, not proof-read
date: '2027-01-02T11:00:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `src/skills/tests/schedule.rs` reads each cron example out of `pmtui-schedule`'s shipped
text and asserts what the text claims for it. A quoted sentence edited away fails by name.

**Evidence:** the skill SHIPPED WITH TWO FALSE CLAIMS and nothing caught them. It was written against
the parser as it stood, and taught that a `*` field "abstains and lets the other field decide" and
that a step "needs `*` or a range before it, so write `*/5` and not `5/10`". Within the same day,
"the cron date pair ANDs when either field is star-led" (2026-12-31) made the first wrong and the
Vixie step rule made the second wrong. Every gate stayed green: `plain_language.rs` checks SENTENCE
LENGTH, not truth, and nothing else reads the file at all.

THE EXISTING SKILL TESTS ALL CHECK SHAPE, NOT CLAIMS. `plain_language` counts words,
`option_voice` checks pronouns, `coordinator` checks that one skill does not restate another's
vocabulary. None of them could tell that a documented example had stopped being true, and a skill is
read by an agent that will act on it.

**Rejected: proof-reading the skill whenever the parser changes.** That is the discipline that
already failed — the prose was reviewed five times in the same day while two of its sentences were
false, because each review was about the code in front of it.

**Rejected: generating the examples from the parser.** The point of an example is that a human chose
it to teach something; a generated table teaches nothing and would drift in the other direction,
documenting whatever the code happens to do.

**Consequence:** the test couples the text to the behaviour in both directions. Changing the parser
fails it, and editing the sentence out fails it too, naming the test to change in the same commit.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

