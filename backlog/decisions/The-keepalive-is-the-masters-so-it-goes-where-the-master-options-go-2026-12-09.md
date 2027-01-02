---
id: decision-110
title: >-
  The keepalive is the master's, so it goes where the master options go
  (2026-12-09)
date: '2027-01-02T10:56:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `multiplex()` carries `ServerAliveInterval`/`ServerAliveCountMax` beside
  `ControlMaster`/`ControlPath`/`ControlPersist`, so EVERY form has them, including the two `-t`
  forms (`attach_argv`, `update_argv`) that bypass `batch()`. `serve_argv` loses the splice that
  used to add them for itself alone, and the `saturating_sub(3)` index arithmetic goes with it.
- **Evidence, and it is the whole point** — `ServerAliveInterval` is implemented in the ssh
  CLIENT'S TRANSPORT LOOP, and a multiplexed SLAVE has no transport: it proxies file descriptors
  over the control socket. So the option does nothing on a slave and everything on the master.
  Before this, only `serve_argv` carried it — and the poll LISTS before it tends the channel, so
  `serve` is essentially never the connection that becomes the master. The keepalive was dead
  configuration. (Reasoned from OpenSSH's structure and `ssh_config(5)` on this machine, not
  measured against a live sshd: standing one up is a listening socket, which a review does not get
  to open.)
- **Rejected** — putting it on `batch()`, which was the first cut of this change. `batch` covers
  nine forms; `attach_argv` and `update_argv` carry `multiplex` WITHOUT it, so either one can
  become the master with no keepalive, and `ControlPersist` counts time with no client connections
  — a 2s poll renews it indefinitely. One keepalive-less master would then govern every one-shot
  slave for the life of the dashboard: verbatim the failure this change exists to stop, through the
  shared master rather than through a thread. "Neither is on a poll thread" was the wrong
  criterion; the right one is "can this form create the master". Found by review.
- **AND THE TRADE-OFF THE FIRST CUT WORRIED ABOUT WAS ILLUSORY.** Withholding the option from the
  human's attach was meant to avoid dropping their session on a network blip — but in the normal
  case that attach is a SLAVE on the poll's master and already dies when that master's keepalive
  fires. The cost is paid either way; withholding it bought only the hole.
- **It does NOT bound a far command that is alive and silent**: sshd answers the probes. Only a
  real deadline closes that, and it needs its own answer — see `docs/review-backlog.md`.
- **Consequence** — a wedged slave is freed when the master's keepalive fires: the master exits,
  the control socket closes, and the slave's read returns. That is precisely the bound
  `run_bounded` cannot provide, since it bounds SIZE and not TIME. The cost of a genuine 90s
  outage is one cold 1.86s handshake afterwards, against an unbounded hang before.
  `every_ssh_form_shares_one_connection` asserts the keepalive in the SAME loop as the multiplexing
  options, over all eleven forms, so the two lists cannot drift — a separate list is what let the
  first cut exclude two forms.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

