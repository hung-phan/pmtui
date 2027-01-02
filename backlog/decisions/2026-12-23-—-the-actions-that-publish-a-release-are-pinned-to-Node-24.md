---
id: decision-261
title: 2026-12-23 — the actions that publish a release are pinned to Node 24
date: '2027-01-02T10:59:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `actions/upload-artifact` goes to v7.0.2 and `actions/download-artifact` to v8.0.2,
SHA-pinned with their tags in trailing comments as the rest of `release.yml` is.

**Evidence.** Every darwin build on v0.4.11 warned: "Node.js 20 is deprecated. The following actions
target Node.js 20 but are being forced to run on Node.js 24:
`actions/upload-artifact@ea165f8d…`". The human read that in the web UI; the API never showed it.
GitHub is FORCING the old action onto Node 24 today, so it still works — and when that forcing ends
the upload step breaks, which breaks every `build` leg's handoff to `release`, which means nothing
publishes at all. The fix is in our own file, unlike the arm64 capacity problem beside it.

**v6 is the fix; v7 and v8 are where the fix lives now.** `upload-artifact@v6.0.0` is the release
that moved to `runs.using: node24` (minimum runner 2.327.1, which hosted runners satisfy). v7 adds
direct uploads and an ESM rewrite on top, and v8 of `download-artifact` is its MATCHED PAIR, since
both carry the direct-upload path.

**Checked against the pinned SHAs rather than assumed.** These are several major versions apart and
upload v4 was itself a breaking redesign, so the inputs this workflow actually uses were read from
each action's manifest at the exact SHA being pinned: `name`, `path` and `if-no-files-found` survive
on upload; `path` and `merge-multiple` survive on download; both report `using: 'node24'`. `archive`
defaults to true, so the zip round-trip between the two legs is unchanged.

**A breaking change kept deliberately.** download v8 makes a digest mismatch an ERROR rather than a
warning. For a release that is the point: a corrupted asset now fails the run instead of being
published, so `digest-mismatch` is left at its new default.

**NOT VERIFIED, and it cannot be from here.** Only a real release run exercises upload and download
together, and v0.4.11 has not published — three `build darwin/arm64` cancellations skipped `release`
every time. So this is checked by manifest inspection and not by use, and the next release is its
first real test. It also does NOTHING for the capacity problem: a current upload action still cannot
publish when a build leg never receives a runner.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

