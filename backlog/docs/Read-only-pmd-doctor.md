---
id: doc-12
title: Read-only pmd doctor
created_date: '2027-01-02T12:04:00Z'
labels:
  - design
---
pmd doctor reports PASS, WARN, FAIL or SKIP per installation and session check — registry coherence, JSON validity, markers, executables, tmux inventory, orphan state — and prints manual remediation rather than repairing anything. It takes no lock and launches nothing, so it is safe to run while pmd and live terminals are up, and its exit codes and JSON shape are a contract for automation.
