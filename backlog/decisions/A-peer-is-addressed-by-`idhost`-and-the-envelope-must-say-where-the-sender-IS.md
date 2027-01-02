---
id: decision-90
title: >-
  A peer is addressed by `id@host`, and the envelope must say where the sender
  IS
date: '2027-01-02T10:55:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `pmtui message --to <id>@<host>` delivers to a session on another machine,
  through the SAME `pmtui session --message` delegation and the same `shq` quoting the dashboard's
  `s` uses on a remote row. `host` is a label from the sender's own `pmtui.json`, resolved through
  `settings_path(registry)` — which `message_cli` can already derive, so this needs no dashboard.
  A bare `<id>` keeps meaning "in my own fleet", unchanged.
- **THE ENVELOPE WAS THE REAL BUG, and it is the `(host, id)` family again.** `message::envelope`
  prints `reply with: pmtui message --to {from}`, and `from` is a bare session id. Sent ACROSS
  machines that instruction is not merely useless — it is the collision: the recipient runs
  `--to pmtui`, which resolves in the RECIPIENT's registry, so if that machine happens to hold a
  session of the sender's name the reply goes to the WRONG SESSION, on the right machine, with no
  error. Exactly the shape that made `d` purge a local namesake. So a cross-host envelope names
  the sender as `id@host` or it must not print a reply command at all.
- **AND THE SENDER CANNOT KNOW ITS OWN LABEL ON THE RECIPIENT.** `hosts` is hand-edited per
  machine: this laptop calls the devbox `devbox`, and the devbox has no entry for the laptop at
  all. `RemoteHost::ssh` is the canonical identity and `display()` is only a local label, so the
  envelope carries the SSH TARGET and the address parser accepts either form. When the sender
  cannot name a route home, the envelope says so instead of printing a command that will fail.
- **THE REPLY LEG NEEDS REVERSE SSH, which is a fact about the network and not a design choice.**
  Two-way chat works between mutually reachable hosts. A laptop behind NAT can reach a devbox and
  not the other way about, so that pair is send-only however the code is written. NOT ASSUMED EITHER
  WAY HERE: this machine does listen on 22, and whether the devbox can route to it is the human's
  to answer.
- **Rejected for the reply leg: a mailbox the sender polls.** AGENTS is explicit — "a reply is just
  a send back — no mailbox, no polling, no blocking". A pull would also make a reply arrive only
  while a dashboard runs, and `message` deliberately works with none.
- **Consequence** — the hop ledger is keyed by the FULL address, so six sends to `bot@devbox` do
  not spend the budget for a local `bot`. One extra `--list` round trip per remote send learns the
  far registry path (~0.10s over the held ssh master), rather than assuming the far default, which
  AGENTS warns is wrong for a host on a non-default registry.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

