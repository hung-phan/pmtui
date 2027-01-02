---
id: doc-9
title: Conversation fork
created_date: '2027-01-02T12:03:57Z'
labels:
  - design
---
f forks the selected session through the engine's own fork or resume path, creating a Standard child in the same project with the same engine, model, goal and directive, its own terminal, and an identity captured from the engine. The source is left untouched, and the fork is refused while the source is attached, streaming, or has no known conversation identity.
