---
id: decision-375
title: No automation answers a trust dialog
date: '2027-01-02T12:03:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Auto-answering grants sandbox-escaping permission that only the human may decide, and a blind Enter hid the real gate result.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
pmd, the decider and every test recognise a Codex or Claude trust dialog and never answer it, and a test waits for the composer and fails when the dialog is up. Every keystroke rechecks for a dialog first.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

