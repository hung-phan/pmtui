---
id: decision-297
title: 2026-12-30 — an immediate refusal keeps the field and the text in it
date: '2027-01-02T10:59:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `submit_remote_directive` answers whether the field MAY CLOSE, and `submit_rename` returns
on `Refused` without closing. The field and its text survive a refusal.

**Evidence:** `pmtui-codex` dispatched one write, reopened the directive editor, typed different text
and submitted. The second write was correctly refused — and the mode went to `Normal` with the typed
words gone and nothing on the wire. `prompts.rs` set `mode = UiMode::Normal` BEFORE delegating, which
was right while every verb was synchronous and became wrong the moment one could be refused
immediately by the in-flight gate.

**Consequence:** the same rule the Message composer learned in "a remote send is dispatched, and only
its own answer spends it" (2026-12-30), now stated for the fields: a refusal spends nothing. The
difference is that a send's refusal arrives through the drain and these arrive at once, which is why
this one is a return value and not a tagged answer.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

