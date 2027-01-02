---
id: decision-247
title: 2026-12-23 — a live but empty server is not a failed kill
date: '2027-01-02T10:58:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`terminate`'s final `bail!` caught a diagnostic that names no session, so `session_ops::remove`
refused with "its terminal could not be stopped" for a row whose terminal demonstrably does not
exist. The row could not be removed at all while that server stayed up.

**MEASURED on tmux 3.6a, with a correction the row did not have.** A tmux server does NOT stay up
with zero sessions by default — it exits with its last session, which gives the SILENCE case
(`no server running on …`), not this one. The live-but-empty state needs `set-option -s
exit-empty off`. With it:

```
$ tmux -L <sock> kill-session -t pm-absent
exit: 1
stderr: no current target
$ tmux -L <sock> display-message -p 'ID:#{pid}:#{start_time}' \; list-sessions -F 'S:#{session_name}'
exit: 0
stdout: ID:912498:1798002588        # identity present, ZERO S: rows
```

Reproduced twice independently on this host. So the fix's premise — that the same empty server
answers the listing — is tmux's own behaviour, not an inference.

**Chosen.** At the `bail!` SITE ONLY, below all three existing arms, ask `observe_server`: a server
that answered and does not list the target is `Killed::AlreadyGone`; nothing answering is
`Unconfirmed`; the target present and the kill still failed is the only thing left for `bail!` to
mean. `session_already_gone`'s four measured wordings and the silence-first ordering that protects
them are byte-for-byte untouched.

**Rejected, and this is why the row said so.** Adding `no current target` to the substring
predicate: `pmtui-codex` refused that route on 2026-12-22 because a diagnostic that names no target
cannot be read as an absence, and a bare match lets tmux's own wording decide whether files get
deleted. The listing answers the same question structurally.

**What this arm does NOT prove.** `AlreadyGone` here does not compare the identity it just received
— deliberately, matching the existing `can't find session` arm — so substitution protection stays in
broker policy (`attest`, `reach_for_removal`). That gap is pre-existing and has its own row; this
change neither widens nor narrows it. `no sessions` is left as `Unconfirmed`: already `Ok`, already
conservative, and widening it needs its own evidence.

`docs/SPEC.md` is unchanged ON PURPOSE. It already requires keeping a job's files only "until a
terminal server says the session is gone", and a live but empty server IS such a server — the code
was out of line with the guarantee, not the other way round.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

