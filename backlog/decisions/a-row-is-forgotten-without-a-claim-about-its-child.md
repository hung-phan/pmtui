---
id: decision-343
title: a row is forgotten without a claim about its child
date: '2027-01-02T11:00:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. A confirmed review-backlog row, open since 2026-12-31, when a user hit the dead end on
their own fleet.

**The dead end.** A row recorded `3962112:1798736400`; its socket was answered by
`941706:1798746001`; `/proc/3962112` was absent. Every route refused. `--launched-on` is read ONLY
for a row whose records name no socket, and a scheduled entry's socket is reoccupied by its next
firing (`scheduler::job_socket` reuses one name per entry with `exit-empty off`), so the refusal is
PERMANENT rather than transient. The person had no way to say "that server is gone".

**Chosen: a new verb that claims nothing, `session --forget --yes`.** It drops the row and the
registry entry. It kills no terminal, writes no receipt, prunes no worktree and purges no state —
so it needs no proof about the server, because a wrong guess has nothing to destroy. It NAMES what
it kept, since those files become the person's to deal with and a caller told only "forgotten" would
reasonably think they were gone. All three dead-end refusals now name it, which is the half that
makes it findable: a capability nobody is told about does not close this row.

**Rejected: widen `--launched-on` to a row whose socket nothing answers.** A smaller diff, and the
wrong shape. It would make the EXISTING destructive path — kill, `cancelled` receipt, worktree
prune, state purge — reachable on the strength of silence, which `docs/DESIGN.md` forbids in as many
words. Two fixes that read an empty address or an absent pid as proof of death were already tried
and reverted for exactly that, each having let a removal destroy a live job's checkout. With
`--launched-on` the person attests an identity and the product then destroys; with `forget` the
person attests nothing and the product destroys nothing. → `docs/decisions.md`, "an address proves
nothing about a server, and /proc proves nothing about another namespace".

**It takes the spawn-broker lease for a job row**, like every other drop of one, because
`docs/SPEC.md` says the holder of that role is the one that removes a job, and that is not relaxed
by the removal being gentler. **It ACCEPTS an unlocked registry lease**, where `remove` refuses one:
`refuse_an_unlocked_deletion` exists because a removal deletes a resume marker, a worktree and a
state subtree while nothing holds back a writer re-creating the session underneath it. A forget
deletes no file, so its whole scope is the row, which the launch re-check inside the final write
already covers.

**`--expect-instance` qualifies it**, because forgetting the wrong instance is exactly the harm that
guard exists for.

**AND A FORGET WAS A DELAYED KILL UNTIL THE MAC SESSION MEASURED IT.** `daemon::reap::
sweep_orphan_loops` ends every `pm-*` session with no row, and a forget makes exactly that. With
real panes on macOS: a forgotten job row and a forgotten chat row both kept running, then `pmd`
logged "startup swept 2 orphan project terminal(s)" and both were gone. The control — the same rows
without a forget — survived the same start. An install restarts pmd, so this was not a corner.

That defeats the verb's whole promise, so it now REFUSES while a session of that name is present on
this driver's socket. The test that asserted the old behaviour — a live pane forgotten and left
running — now asserts the refusal, because its premise was the bug.

**THE CONDITION IS THE SWEEP'S OWN, AND GETTING THAT WRONG COST A SECOND ROUND.** The first gate
asked `reach_for_removal` for `Reach::EndIt`, which is a verdict about whether a KILL could be bound
to the right server. That is a different question, and the difference is a hole: a live pane whose
row records no socket answers `Refuse` — unknown endpoint — so it fell straight past the gate and
the next pmd start swept it. THAT IS THE VERY ROW whose `--remove` refusal recommends this verb. The
`AnotherServer` verdict had the same hole wherever the replacement server held a pane of that name.
The Mac session measured the first and read the second.

`sweep_orphan_loops` kills BY NAME on the socket it runs against, so `observe_server(session)` is
the whole condition and nothing about identity bears on it. A dead or silent server answers nothing
and still passes, which is the dead end this verb is for; a live child on ANOTHER server is outside
that sweep's reach as well as this probe's. A live NAMESAKE on our own socket is refused too, which
is correct for a different reason: forgetting the row would have the sweep end an unrelated
terminal.

**AND NEITHER VERB MAY SEND A PERSON TO THE OTHER AND BACK.** `--remove` refuses a row whose
recorded server is not this one and recommends `--forget`; `--forget` refuses because a pane of that
name is here. A bare "use `--remove`" closes a CIRCLE, and the person walks it until one of the two
terminals ends by itself. The Mac session found this by reading, after it had cleared every other
case. So the forget refusal names the way out for the case at hand: where the row records ANOTHER
server the pane here is not its child, and only a pmtui on that server can remove the row; where the
row records NO server a person may vouch that it ran here, with `--remove --launched-on`.

**A THIRD CIRCLE CAME FROM COMPARING A NAME WHERE A PROCESS WAS MEANT.** A row recording THIS
socket name, whose server process has since been replaced, matched the same-server arm and was told
to use `--remove` — which refuses on exactly that identity mismatch and recommends `--forget`. The
`observe_server` answer already carries the identity, so the gate compares it: where the recorded
server and the answering one differ, the terminal here is not this row's child whatever the socket
is called, and no verb on this machine is offered. → `docs/decisions.md`, "a socket path is an
address, not a server process".

**AND THE FIRST VERSION REPORTED A DROP IT HAD NOT MADE.** `pmtui-codex` found it by reading the
MERGED code, which is the review round that usually does not happen. The `retain` that performs the
drop returns `()`, so `forget` ran it and answered `Ok` whatever it did: a guarded forget whose row
changed identity between the guard and the write said "forgotten" about a row still listed. The
count is now taken inside the closure, against the registry that write actually saw, and a drop that
did not happen is `Stale` — the answer to a confirmation that went stale is a new one.

WHERE THAT GAP ACTUALLY IS TOOK A FAILED ATTEMPT TO FIND, and the failure is the product being
right. While the write lease is HELD no other writer can move the row, so the guard and the write
always agree — staging a second `Registry::update` inside the call DEADLOCKS against forget's own
lease. The gap is the UNLOCKED lease an unguarded forget accepts on purpose: there the row can go
between the read and the write, and "forgotten" would be a claim about a row this call never
touched. The test stages a writer at the probe, the one call made between the read and the write,
and fails with the check neutralised.

CI FOUND THE COVERAGE BEFORE I DID. The first version of this fix shipped the branch with the gap
merely DOCUMENTED, and the per-file gate failed `bin/pmtui/session_ops.rs` at 94.97% lines. An
honest note about an uncovered branch is not a substitute for covering it, and the 95% bar is what
said so.

**AND `--expect-instance` NOW NEEDS A HELD LOCK.** An unguarded forget accepts an unlocked lease
deliberately — its whole scope is the row, it deletes no file, and refusing would take away a
person's only way out on a read-only mount. The guard is a different promise: that the row did not
change under the confirmation, which nothing can make while another writer is unrestrained. So the
guarded form alone refuses, retryably. The asymmetry is the point, and its test asserts both halves.

**One residue, documented rather than fixed.** A chat row records no socket, so a forget run against
the WRONG `--socket` cannot see its live pane, and pmd on the right one then sweeps it. The verb has
no way to know which server to ask. The success `detail` therefore NAMES the server it asked, which
is all it can honestly offer.

**The same review found the guard comparing the wrong field.** It compared `launch.request_id`,
which is the launch re-check `remove` uses as a BELT, not the identity every guarded verb compares.
Measured: the row's real instance token refused, the request id dropped the row, and a chat row with
no launch could never match at all. It goes through `a_row_that_is_not_the_one_confirmed` now, and
the `retain` belt compares `instance_id` too.

**And three messages had lost their line continuations**, printing a long run of spaces mid-sentence
— a python-side edit ate the trailing backslash of a Rust string literal. Worth naming because the
compiler cannot see it and `fmt` does not either: only reading the rendered message does.

**Found by the test, not by review: the parse arm did not advance the argument index.** `--forget`
set the verb and then read itself again, so the second `set` reported "give exactly one of" — a
wrong-looking usage error from a correct command line. A CLI verb is four edits (the flag list, the
parse arm, the name, the dispatch) and the index is the one with no compiler to catch it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

