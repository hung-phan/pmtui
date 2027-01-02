---
id: doc-6
title: Agent-dispatched child jobs through a brokered request
created_date: '2027-01-02T12:03:54Z'
labels:
  - design
---
An agent inside a session runs pmtui spawn with one self-contained message; the request is a file in its own state directory, and a single leaseholding broker turns it into a bounded headless child that runs in tmux, reports a structured result and exits. The parent polls a durable receipt for done, needs_human or failed, success retires the row, and any other outcome stays visible until a human clears it.
