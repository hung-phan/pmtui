---
id: decision-276
title: >-
  2026-12-29 — the Scheduler tab names the machines it covers, and the list was
  the liar
date: '2027-01-02T10:59:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** tab `3` lists this machine AND every configured host. Its title names the scope outright
(`SCHEDULER · daily · this machine and devbox`, then `and N hosts`), and every row carries its owner
in a HOST column (`here` / `@devbox`). A row's address is
`Owner { ssh: Option<String>, registry: String, id: String }`; every remote write is delegated to
that host's own `pmtui schedule`.

**Evidence:** the far machine's report named the defect sharply — its tab 1 showed
`@devbox (11) · 1 need you` with this host's rows while tab 3 showed `no scheduled tasks`, and the
header above that list still showed `1 need you` and `10 idle` fetched from this host over ssh.

I READ THAT BACKWARDS and briefed it backwards. The header was never lying: `counts()` in
`render/status.rs` already walks all of `app.projects`, remote rows included, so its tallies were
fleet-wide from the start. The LIST was the single-machine half. Making the list fleet-wide removes
the mismatch, and `render/status.rs` needed no change at all. What remains is only that the header
counts SESSIONS while the list counts TASKS — the same scope under different nouns — which is why
the title states the scope instead of a count being adjusted.

**Alternative rejected:** naming the scope only in the empty state. The mismatch is worst when the
list is FULL, because that is when a reader takes a populated pane for the whole fleet.

**Consequence — what the owner key buys, and each reason is a real case:**

- **The ssh TARGET, not the label.** Two configured hosts may share a label; keying on the target
  keeps them distinct rows that each delegate to the right box, instead of one refusal.
- **The registry is IN the key**, because every delegated write passes it as `--registry`. A host
  repointed between the read and the write then writes NOWHERE rather than somewhere else.
- **Reconcile by reading.** Every delegated write re-lists that host whatever it answered. A create
  carries an `--op-id` minted when the FORM OPENED, so pressing Enter again after a refusal finds its
  own first attempt; `Space` sends an absolute `--enable` or `--disable`, locally as well as
  remotely. Never blind-retry a create or a toggle.
- **`--expect` is the entry as it was SHOWN**, captured when the form or confirmation opened, not the
  row as it now reads. An edit sends only the fields that moved.
- **A far folder and time are sent as TYPED.** This machine refuses `9am` and notices a change; it
  never canonicalises a far path, and `n` aimed at a host offers no completion from this disk.
- **Only `Listed` assigns rows.** `Unreachable`, `Unsupported` and `Refused` write a note and leave
  the rows standing, so a host that stops answering does not read as a host with no tasks.

A delegated write runs INLINE, so a keypress aimed at a slow host blocks the dashboard for up to
ssh's `ConnectTimeout`. That is the cost every delegated verb already pays, and `Space` now pays it
too. The far list is read once per tab-open plus once after each write, so a far schedule changed by
somebody else while you sit on the tab appears when you leave and return.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

