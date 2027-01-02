---
id: TASK-241
title: 2026-12-31 — the installed name is pmtui
status: Done
assignee: []
created_date: '2027-01-02T11:05:01Z'
labels:
  - journal
dependencies: []
ordinal: 241000
workflow_history:
  - at: '2027-01-02T11:05:02Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `install.sh`'s `APP` is `pmtui` with `LEGACY_APP` as a compatibility surface;
`release.yml` publishes both asset names from one build; `install_prebuilt` asks for both;
`adopt_legacy_state` carries the version marker forward; `app::updates::installer_in` answers either
installer root by existence; `PMTUI_*` env vars with `AGENT_MANAGER_*` as fallback; the
source-checkout detector matches `$REPO` instead of `$APP`; `--uninstall` clears both roots;
`docs/GUIDE.md` paths.

**Why** — the project is `pmtui` everywhere a person reads it, and the installed directories and
release assets were the last place still saying otherwise.

**Evidence** — three new install.sh cases and one new unit test. Mutations: deleting `$LEGACY_APP`
from the asset loop fails `test_a_release_before_the_rename_is_found_under_the_old_asset_name` with
rc 10 (verified). The existing `test_checksum_mismatch_is_fatal` was passing for the wrong reason
after the rename — the planted checksum named the legacy asset, so the run died on "not listed"
rather than on a mismatch — and its fixture now names the current asset. 1936 bin tests.

**Follow-ups** — the runtime lock root and the ssh control directory still say `agent-manager`;
moving the first needs a release that takes both lock paths. A later release drops the legacy asset
name. Both are backlog rows.
<!-- SECTION:FINAL_SUMMARY:END -->
