---
id: decision-371
title: A refused or pending form keeps the text that was typed
date: '2027-01-02T12:02:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Clearing on dispatch discarded prose typed after the send, and an editable create form let a second Enter make a second session.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A composer, field or form closes only when the answer to its own send arrives, and an immediate refusal reopens it with the text intact; a draft clears only on the answer to the send that carried that exact text and tag. While a far create is out its form is read-only and only Esc dismisses it.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

