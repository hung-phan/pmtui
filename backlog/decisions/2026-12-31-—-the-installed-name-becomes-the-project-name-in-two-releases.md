---
id: decision-302
title: 2026-12-31 — the installed name becomes the project name, in two releases
date: '2027-01-02T10:59:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `install.sh`'s `APP` is `pmtui`. The release publishes the SAME binaries under both
`pmtui_<ver>_<os>_<arch>.tar.gz` and the legacy `agent-manager_...`; `install_prebuilt` asks for both
names, newest first; `adopt_legacy_state` copies the version marker and manifest into the new state
directory; `app::updates::installer_in` answers either installer root by EXISTENCE, newest first;
and `PMTUI_BIN_DIR` / `PMTUI_LIBEXEC` / `PMTUI_NO_UPDATE` are read with the `AGENT_MANAGER_*` names
as fallback.

**Evidence:** the ordering is what makes it safe, and it is forced by `refresh_self`. A launcher
runs `bash $STATE/install.sh --update`, and that script replaces its own stored copy but
deliberately does NOT re-exec — the running shell keeps its inode, as its comment says. So the OLD
code does the fetch in the run that stores the new script, and the new script first acts one update
later. A release that published only the new asset name would therefore 404 for every installed copy
on the day it landed, and `download`'s failure is reported as "no prebuilt binary for this
platform", which is a true sentence about the wrong thing: those installs fall back to a source
build or simply stop. Both names published, and both asked for, makes the two directions work — an
old script reaches a new release, and a new script reaches an old tag. Tests fail without each half:
removing the asset fallback fails
`test_a_release_before_the_rename_is_found_under_the_old_asset_name` with rc 10 (verified by
deleting `$LEGACY_APP` from the loop).

**Rejected:** MOVING the legacy state and cache directories. A legacy launcher may be holding
`$LEGACY_CACHE_DIR/update.lock` and about to write `$LEGACY_STATE_DIR/install.sh` at that very
moment, so moving them is how a half-finished update becomes an install with no script. Copying two
small files cannot lose anything, and `--uninstall` removes both roots so "uninstalled" stays true.

**Rejected for now:** renaming the RUNTIME LOCK ROOT (`src/lease.rs`) and the ssh control directory
(`src/remote/host.rs`). The earlier note claimed the dashboard's single-instance lock lives there;
it does not — `pmtui_lock_path` and `daemon_lock_path` are both registry-relative. What lives there
is `pmd-owner`, and a build at a new path CANNOT see a lock held by a build at the old path, so the
move is itself the hazard it guards against: two pmds on one tmux server, each reaping the other's
rows. That move needs a release that takes both paths. Neither name is visible to a person, so the
visible rename shipped without them. → `docs/review-backlog.md`.

**Consequence:** the legacy asset name must keep being published until a release can state that no
pre-rename install remains, and `Cargo.toml`'s package name is still `agent-manager` — which is why
the source-checkout detector now matches `$REPO` in `Cargo.toml` rather than `$APP`, a test that
cannot drift with either name.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

