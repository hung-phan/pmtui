---
id: decision-341
title: a derived path is only as unique as the spelling it came from
date: '2027-01-02T11:00:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. A confirmed review-backlog row, fixed rather than recorded, because the harm is silent.

**The defect.** `Registry::load` follows a file symlink, so one registry can be named by two paths.
Every path the product derives from a registry is that path plus a suffix, or a hash of it. So two
processes naming one registry through different spellings took DIFFERENT broker leases and BOTH
brokered — and wrote their spawn requests into different `<registry>.scheduler` directories, where
each broker watched only its own. `spawn_broker_lock_path`'s own doc comment claimed the opposite,
"every spelling of the registry's path names the same lock", and so did the scheduler lock comment
in `fire.rs`. Both are corrected.

A LOCK IS PER INODE, which is why the test holds the lease under one spelling and PROBES the other
rather than comparing two strings. Two equal paths would not have proved the kernel agrees.

**Chosen: resolve at the derivation, not at the argument.** One `lease::canonical_registry`, called
from the choke points each family already funnels through — `registry_sibling` in `lease.rs`,
`sibling` in `scheduler.rs`, and `Registry::save` and `Registry::lease`. A handful of call sites, and
every sibling path, the write lock and the save itself agree.

**Rejected: canonicalise the `--registry` argument at each entry point.** It reads like the tidier
layer and it is the riskier one. The canonical spelling would then propagate into stored state and
into a managed pane's `PMTUI_REGISTRY`, and — the part that decided it — a test computing a derived
path from its own tempdir would disagree with the product on macOS, where `/var` is a symlink to
`/private/var`. Resolving inside the derivation puts the test and the product on ONE function, so
they cannot disagree. The Mac session had just lost a day to exactly that class of assumption in
the scheduler tests.

**Rejected: refuse a registry argument that is a symlink.** It would refuse to start on any machine
whose home is symlinked, and this devbox is one (`/home/phahng` → `/local/home/phahng`). Refusing to
run is worse than the bug.

**A SIBLING PATH IS RESOLVED AND A HASHED NAME IS NOT, and that asymmetry is the upgrade.** I first
wrote here that there was no upgrade window, reasoning that both spellings of a sibling path name
one inode under a symlinked directory, so an old build and a new one still exclude each other. True,
and it does not cover a name that is a HASH of the path string: resolving that RENAMES the lock.

The Mac session measured it against a pre-resolution pmd, with the registry under a `/tmp` that is a
link on macOS — and the same holds on this devbox, where `/home` links to `/local/home`. The old
client said `pmd_ready true`. The resolved client said "no pmd runs here", then "socket belongs to
another registry" with `--start-pmd`. It HEALS when the binary is replaced in place, because pmd
restarts itself on the new build, and not when the running one came from another path, such as a
dev build.

So `registry_socket_lock_path` and `job_socket` keep the literal spelling, and only the sibling
paths — the broker lease, its waiters file, the write lock, `<registry>.scheduler`,
`<registry>.schedules.json`, `<registry>.scheduler-state.json` — are resolved. Resolution where it
costs nothing; the literal spelling where renaming it would lose a running pmd, or leave a scheduled
job on a tmux server the new name does not point to.

What that leaves open, and it is written here rather than fixed: a registry reached through a FILE
alias still gets a dashboard singleton and a job socket per spelling. The failure is two dashboards,
which a person can see. `a_hashed_lock_name_is_not_resolved_so_an_upgrade_keeps_seeing_it` exists so
nobody finishes the job without reading this.

**AND A SAVE USED TO WRITE OVER AN ALIAS, NOT THROUGH IT — which made the rest of this moot after
the first write.** `write_json_atomic` renames a temporary file into place, and a rename REPLACES a
symlink with a regular file. The Mac session ran `session --pause` through an alias: the alias
became its own regular file saying `enabled: false`, the target still said `true`, and the write
lock landed beside the alias. One fleet, two registries, diverging in silence — on this build and on
every build before it. `Registry::save` and `Registry::lease` now resolve, so the save writes the
target and the alias stays a link. Reproduced and re-run against the fix.

**The file is usually absent**, since a first run creates it, so the parent is resolved instead and
the name re-joined. A path nothing can resolve is returned unchanged: the caller opening it reports
the real error, where a path invented here would move the failure somewhere harder to read.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

