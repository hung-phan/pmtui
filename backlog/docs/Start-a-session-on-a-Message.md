---
id: doc-8
title: Start a session on a Message
created_date: '2027-01-02T12:03:56Z'
labels:
  - design
---
The Standard create form focuses an optional Message, passed as the fresh CLI's first positional argument so the session starts on that work rather than at an empty prompt. The registry records the message for audit and never replays it on restart, resume or a retry.
