---
id: decision-354
title: the legacy asset name stops being published
date: '2027-01-02T11:01:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02, v0.6.0. The human, reading a release's asset list: *"why do we release both agent-manager
and pmtui? why can we just use pmtui"*.

**Chosen:** `release.yml` publishes only `pmtui_<ver>_<os>_<arch>.tar.gz`. The `cp -r` that produced
`agent-manager_...` from the same tree is gone.

**Evidence, which is the statement "the installed name becomes the project name, in two releases"
(2026-12-31) said a release would have to make.** GitHub counts downloads per asset, summed across
the four platform tarballs of each name:

| tag | `agent-manager_*` | `pmtui_*` |
|---|---|---|
| v0.5.12 | 4 | 6 |
| v0.5.11 | 4 | 6 |
| v0.5.10 | 4 | 6 |
| v0.5.9 | 4 | 6 |
| v0.5.8 | 4 | 4 |
| v0.5.7 | 4 | 6 |
| v0.5.6 | 4 | 6 |
| v0.5.5 | 4 | 4 |
| v0.5.4 | 5 | 7 |
| v0.5.3 | 5 | 8 |
| v0.5.2 | 7 | 5 |

THE LEGACY COUNT IS A FLAT 4 ON EIGHT CONSECUTIVE RELEASES, which is ONE PER PLATFORM. An install
fetches ONE platform, so a constant four-of-four is the shape of a crawler and not of four installs
that each update exactly once per release. It was 7 immediately after the rename and decayed to that
floor, while every VARIABLE download in the table is on the new name.

**What is NOT removed, and must not be:** `install.sh`'s `LEGACY_APP` fallback, and
`test_a_release_before_the_rename_is_found_under_the_old_asset_name`. The two names served two
DIRECTIONS. Publishing both let an OLD script reach a NEW release; asking for both lets a CURRENT
script install an OLD TAG, which carries the legacy name and nothing else. Only the first direction
is being retired, and the second one is permanent for as long as those tags exist.

**The risk accepted.** The flat 4 is not PROVEN to be automated — four real users, on four different
platforms, each updating once per release would look the same. If any such install exists it now
404s, and `download` reports that as "no prebuilt binary for this platform", which is a true sentence
about the wrong thing. It is recoverable by one manual re-install and nothing on this side can detect
it, which is why the human was given the choice rather than a recommendation alone. They chose to
remove it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

