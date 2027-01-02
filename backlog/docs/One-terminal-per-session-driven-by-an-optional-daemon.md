---
id: doc-2
title: One terminal per session, driven by an optional daemon
created_date: '2027-01-02T12:03:50Z'
labels:
  - design
---
Every project session owns one persistent tmux terminal that a human can attach to, and pmd is an optional headless driver that wakes it on a cadence while the row is on Autopilot and nobody is attached. Mode switches never restart the terminal, and a session keeps one conversation resumed by explicit id. This absorbs the earlier split between a human chat terminal and a separate loop terminal, and the native phase-machine harness that preceded it.
