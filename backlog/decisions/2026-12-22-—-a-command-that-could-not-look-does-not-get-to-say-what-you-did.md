---
id: decision-219
title: 2026-12-22 — a command that could not look does not get to say what you did
date: '2027-01-02T10:58:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `run_cancel` discriminates on `std::io::ErrorKind`. `NotFound` is the only absence and
keeps `invalid_argument`, "this session never asked for request X". Every other read failure answers
`request_unwritable`, "rerun this command later".

**Evidence.** With the requests directory unreadable, the receipt read and `request_file_present` both
answered false, so the command asserted a fact about the PAST — that this session never asked for the
request — having never managed to look. Measured on this box, rustc 1.98.1: a file where the requests
directory belongs gives `NotADirectory` (raw 20), and a directory at mode 000 gives
`PermissionDenied` (raw 13). Neither is `NotFound`, so both now take the honest arm. Pre-1.83
toolchains answer `Uncategorized` for ENOTDIR, which is also not `NotFound`, so the branch is
MSRV-safe.

**Why the wrong code mattered more than it looked.** `skills/pmtui-spawn/SKILL.md` says of
`invalid_argument`: "nothing ran. Fix the argument, then retry with a NEW id." So a transient
permission fault made an agent abandon the request id and dispatch under a fresh one — which the same
skill forbids everywhere else ("Never make a new id for the same task"), and which is the duplicate
child the whole receipt-disposition arc exists to prevent. `request_unwritable` is already documented
as "rerun the same command, with the same `--request-id`, later", which is exactly right.

**It is the same discriminator the receipt side already uses.** `read_receipt_disposition` answers
`Missing` only when `symlink_metadata` fails, on the same reasoning: a read that could not look is not
a reading of absence. → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent
one".

**Alternative rejected.** Changing `request_file_present` for every caller. Its other caller sits
inside `if let Some(previous) = disposition.understood()`, so `read_receipt` has already opened and
parsed a file in that directory — proving it traversable, so only ENOENT can reach the stat there. And
the false direction is the safe one: a spurious `false` returns the receipt it just read instead of
republishing, so no duplicate child. Left alone deliberately, which an independent review asked to
have recorded rather than inferred.

**Consequence.** Exit code 1 for both codes (`CliState::Failed`), so only the DOCUMENT distinguishes
them — which is why `docs/INTERFACES.md` tells an agent to read the document and not the code alone.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

