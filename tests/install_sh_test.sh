#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export AGENT_MANAGER_INSTALL_SH_SOURCE_ONLY=1
# shellcheck source=../install.sh
source "$ROOT/install.sh"

# A fake `npx` on PATH that records its arguments and exits with $FAKE_NPX_RC.
fake_npx_dir() { # fake_npx_dir <dir>
  mkdir -p "$1"
  printf '#!/bin/sh\nprintf "%%s\\n" "$*" >>"%s/args"\nexit "${FAKE_NPX_RC:-0}"\n' "$1" >"$1/npx"
  chmod +x "$1/npx"
}

test_skills_install_runs_npx_pinned_to_the_release() (
  QUIET=0
  dir="$(mktemp -d)"
  STATE_DIR="$dir/state"
  fake_npx_dir "$dir"
  PATH="$dir:$PATH"

  out="$(install_skills v1.2.3 2>&1)"
  [ "$(cat "$dir/args")" = "-y skills add $REPO#v1.2.3 -g -y -a claude-code -a codex" ]
  printf '%s\n' "$out" | grep -q 'Installed the pmtui skills'

  : >"$dir/args"
  install_skills "" >/dev/null 2>&1
  grep -q "^-y skills add $REPO -g " "$dir/args"   # a source build takes main
  rm -rf "$dir"
)

test_skills_install_never_fails_without_npx_or_on_an_npx_error() (
  dir="$(mktemp -d)"
  STATE_DIR="$dir/state"
  out="$(PATH="$dir/empty" install_skills v1.2.3 2>&1)"
  printf '%s\n' "$out" | grep -qF "run: npx skills add $REPO#v1.2.3 -g -y"

  fake_npx_dir "$dir"
  out="$(FAKE_NPX_RC=1 PATH="$dir:$PATH" install_skills v1.2.3 2>&1)"
  printf '%s\n' "$out" | grep -qF "the pmtui skills are not installed; run: npx skills add"
  rm -rf "$dir"
)

test_skills_install_gives_up_on_a_hung_npx() (
  dir="$(mktemp -d)"
  STATE_DIR="$dir/state"
  mkdir -p "$dir/hang"
  printf '#!/bin/sh\nexec sleep 30\n' >"$dir/hang/npx"
  chmod +x "$dir/hang/npx"
  start=$SECONDS
  out="$(SKILLS_TIMEOUT=1 PATH="$dir/hang:$PATH" install_skills v1.2.3 2>&1)"
  [ $((SECONDS - start)) -lt 10 ]
  printf '%s\n' "$out" | grep -qF "the pmtui skills are not installed; run:"
  rm -rf "$dir"
)

test_a_bad_skills_timeout_falls_back_to_120() (
  dir="$(mktemp -d)"
  printf '#!/bin/sh\nsleep 1\n' >"$dir/npx"   # slow enough that an instant watchdog would kill it
  chmod +x "$dir/npx"
  for bad in abc 0 -5 1.5 ""; do
    out="$(SKILLS_TIMEOUT="$bad" PATH="$dir:$PATH" install_skills v1.2.3 2>&1)"
    printf '%s\n' "$out" | grep -qF "(up to 120s)"
    printf '%s\n' "$out" | grep -qF "Installed the pmtui skills"
  done
  out="$(SKILLS_TIMEOUT=7 PATH="$dir:$PATH" install_skills v1.2.3 2>&1)"
  printf '%s\n' "$out" | grep -qF "(up to 7s)"
  rm -rf "$dir"
)

test_an_up_to_date_update_still_installs_the_skills() (
  dir="$(mktemp -d)"
  STATE_DIR="$dir/state"
  mkdir -p "$STATE_DIR"
  printf 'v1.0.0\n' >"$STATE_DIR/version"
  IF_NEWER=1
  QUIET=1
  REQ_VERSION=""
  detect_platform() { :; }
  refresh_self() { :; }
  latest_tag() { printf 'v1.0.0\n'; }
  do_install() { echo "FAIL: reinstalled" >&2; return 1; }
  fake_npx_dir "$dir"
  PATH="$dir:$PATH"

  do_update >/dev/null 2>&1
  grep -q "^-y skills add $REPO#v1.0.0 " "$dir/args"
  : >"$dir/args"
  do_update >/dev/null 2>&1
  grep -q "^-y skills add $REPO#v1.0.0 " "$dir/args"   # npx is idempotent: every update runs it
  rm -rf "$dir"
)

test_checksum_mismatch_is_fatal() (
  OS=linux
  ARCH=amd64
  QUIET=1
  download() {
    case "$2" in
      *checksums.txt)
        printf '%s\n' \
          "deadbeef  pmtui_1.0.0_linux_amd64.tar.gz" >"$2"
        ;;
      *) printf 'payload' >"$2" ;;
    esac
  }
  sha256_of() { printf 'cafebabe\n'; }

  set +e
  marker="$(install_prebuilt v1.0.0)"
  rc=$?
  set -e
  [ "$rc" -ne 0 ]
  [ "$rc" -ne 10 ]
  [ -z "$marker" ]
)

test_missing_both_asset_names_is_the_fallback() (
  OS=linux
  ARCH=amd64
  QUIET=1
  download() { return 1; }

  set +e
  install_prebuilt v1.0.0 >/dev/null
  rc=$?
  set -e
  [ "$rc" -eq 10 ]
)

# A RELEASE PUBLISHED BEFORE THE RENAME carries only the legacy asset name, and the new name
# answers 404 there. `download` reports that as plain failure, which is indistinguishable from "no
# build for this platform" — so taking the first miss as the answer would send every install of an
# older tag to a source build.
test_a_release_before_the_rename_is_found_under_the_old_asset_name() (
  OS=linux
  ARCH=amd64
  QUIET=1
  local work src rc marker asked
  work="$(mktemp -d)"
  src="$(stage_fake_release "$work" 'exit 0' 'exit 0')"
  LIBEXEC_DIR="$work/libexec"
  asked="$work/asked"
  : >"$asked"
  download() {
    printf '%s\n' "$1" >>"$asked"
    case "$2" in
      *checksums.txt) printf 'aa  agent-manager_1.0.0_linux_amd64.tar.gz\n' >"$2" ;;
      *pmtui_1.0.0_linux_amd64.tar.gz) return 1 ;;
      *) cp "$src" "$2" ;;
    esac
  }
  sha256_of() { printf 'aa\n'; }
  install_skills() { :; }

  set +e
  marker="$(install_prebuilt v1.0.0 2>/dev/null)"
  rc=$?
  set -e
  [ "$rc" -eq 0 ] || { echo "FAIL: legacy asset was not installed (rc=$rc)" >&2; return 1; }
  [ "$marker" = "v1.0.0" ]
  # BOTH were asked for, newest first.
  grep -q 'pmtui_1.0.0_linux_amd64.tar.gz' "$asked"
  grep -q 'agent-manager_1.0.0_linux_amd64.tar.gz' "$asked"
  [ -x "$LIBEXEC_DIR/pmd" ]
  rm -rf "$work"
)

# `--check` AND `--update --if-newer` BOTH read `$STATE_DIR/version`, so a fresh new-path state
# directory reads as "not installed by this installer" on a machine that is installed. The marker
# is COPIED, never moved: a legacy launcher may be mid-update in that directory right now.
test_the_version_marker_is_adopted_from_the_legacy_state_dir() (
  local dir
  dir="$(mktemp -d)"
  STATE_DIR="$dir/share/pmtui"
  LEGACY_STATE_DIR="$dir/share/agent-manager"
  mkdir -p "$LEGACY_STATE_DIR"
  printf 'v0.4.12\n' >"$LEGACY_STATE_DIR/version"
  printf '%s\n' "$dir/libexec/pmd" >"$LEGACY_STATE_DIR/install-manifest"

  adopt_legacy_state
  [ "$(cat "$STATE_DIR/version")" = "v0.4.12" ]
  # The legacy copy stays, so a launcher still pointed at it keeps working.
  [ -f "$LEGACY_STATE_DIR/version" ]
  # The manifest comes too, or `--uninstall` would not know what the old install left behind.
  grep -q "$dir/libexec/pmd" "$STATE_DIR/install-manifest"

  # IDEMPOTENT, and a marker already at the new path is never replaced by an older one.
  printf 'v0.5.1\n' >"$STATE_DIR/version"
  adopt_legacy_state
  [ "$(cat "$STATE_DIR/version")" = "v0.5.1" ]

  # Nothing to adopt is not an error.
  rm -rf "$LEGACY_STATE_DIR"
  adopt_legacy_state
  rm -rf "$dir"
)

# A fake release tarball whose two binaries behave however a test needs them to, so the run-probe
# in `install_prebuilt` can be driven without a real cross-platform binary.
stage_fake_release() { # stage_fake_release <dir> <pmd-body> <pmtui-body> -> tarball path
  local dir="$1" pmd_body="$2" pmtui_body="$3" name=pmtui_1.0.0_linux_amd64
  mkdir -p "$dir/$name"
  printf '#!/bin/sh\n%s\n' "$pmd_body" >"$dir/$name/pmd"
  printf '#!/bin/sh\n%s\n' "$pmtui_body" >"$dir/$name/pmtui"
  chmod +x "$dir/$name/pmd" "$dir/$name/pmtui"
  tar -C "$dir" -czf "$dir/$name.tar.gz" "$name"
  printf '%s\n' "$dir/$name.tar.gz"
}

# THE FAILURE v0.1.0 SHIPPED. The download succeeds, the checksum matches and the architecture is
# right — and the binary still cannot start, because it was linked against a newer glibc than the
# host has. Every check that existed passed, the install reported success, and the user was left
# with commands that die on launch. The probe must catch it from the binary's own behaviour, and
# must catch it BEFORE anything is installed.
test_a_binary_that_cannot_run_falls_back_to_source() (
  OS=linux
  ARCH=amd64
  QUIET=1
  local work src rc
  work="$(mktemp -d)"
  src="$(stage_fake_release "$work" \
    'echo "pmd: /lib64/libc.so.6: version GLIBC_2.39 not found" >&2; exit 1' \
    'exit 0')"
  LIBEXEC_DIR="$work/libexec"
  download() {
    case "$2" in
      *checksums.txt) printf 'aa  pmtui_1.0.0_linux_amd64.tar.gz\n' >"$2" ;;
      *) cp "$src" "$2" ;;
    esac
  }
  sha256_of() { printf 'aa\n'; }

  set +e
  install_prebuilt v1.0.0 >/dev/null 2>&1
  rc=$?
  set -e
  [ "$rc" -eq 10 ]
  # NOTHING was installed: an unusable release must never replace a working one.
  [ ! -e "$LIBEXEC_DIR/pmd" ]
  [ ! -e "$LIBEXEC_DIR/pmtui" ]
)

# A SILENT DOWNGRADE NOTHING ON THE MACHINE CAN SEE.
#
# `scripts/link-release.sh --replace-installed` displaces the installed binaries as `<name>.release`
# so the launchers run a working copy. The launchers also auto-update once a day, straight into
# $LIBEXEC_DIR — so an update landing while a working copy is in place leaves a backup of the version
# BEFORE it, and `--restore-installed` then puts that older pair back while `$STATE_DIR/version`
# still names the newer tag. `--check` reports current=latest and `--update --if-newer` says
# "Already up to date", so the machine cannot see that its commands went backwards.
#
# Reproduced by `pmtui-codex` with real release binaries and a real daily launcher update: both
# binaries back at 0.4.12 with `current=latest=v0.5.0`. An install is the ONLY event that knows a
# replacement happened, so it is the only place the backup can be invalidated — comparing versions
# would refuse the ordinary restore, which goes backwards by design.
test_an_install_invalidates_a_displaced_backup() (
  OS=linux
  ARCH=amd64
  QUIET=1
  local work src
  work="$(mktemp -d)"
  src="$(stage_fake_release "$work" 'exit 0' 'exit 0')"
  LIBEXEC_DIR="$work/libexec"
  mkdir -p "$LIBEXEC_DIR"
  # The state a working copy leaves behind: a live pair, and the displaced release beside it.
  printf 'live\n' >"$LIBEXEC_DIR/pmd"
  printf 'live\n' >"$LIBEXEC_DIR/pmtui"
  printf 'old\n' >"$LIBEXEC_DIR/pmd.release"
  printf 'old\n' >"$LIBEXEC_DIR/pmtui.release"
  download() {
    case "$2" in
      *checksums.txt) printf 'aa  pmtui_1.0.0_linux_amd64.tar.gz\n' >"$2" ;;
      *) cp "$src" "$2" ;;
    esac
  }
  sha256_of() { printf 'aa\n'; }

  install_prebuilt v1.0.0 >/dev/null 2>&1

  # The pair was replaced, so neither backup may survive to be restored over it.
  [ -x "$LIBEXEC_DIR/pmd" ]
  [ -x "$LIBEXEC_DIR/pmtui" ]
  [ ! -e "$LIBEXEC_DIR/pmd.release" ]
  [ ! -e "$LIBEXEC_DIR/pmtui.release" ]
)

# AND AN INSTALL THAT DOES NOT HAPPEN LEAVES THE BACKUP ALONE. A release that cannot run here is
# refused before anything is written, so the working copy a person is testing keeps its way back.
test_a_refused_release_keeps_the_displaced_backup() (
  OS=linux
  ARCH=amd64
  QUIET=1
  local work src rc
  work="$(mktemp -d)"
  src="$(stage_fake_release "$work" \
    'echo "pmd: /lib64/libc.so.6: version GLIBC_2.39 not found" >&2; exit 1' \
    'exit 0')"
  LIBEXEC_DIR="$work/libexec"
  mkdir -p "$LIBEXEC_DIR"
  printf 'old\n' >"$LIBEXEC_DIR/pmd.release"
  printf 'old\n' >"$LIBEXEC_DIR/pmtui.release"
  download() {
    case "$2" in
      *checksums.txt) printf 'aa  pmtui_1.0.0_linux_amd64.tar.gz\n' >"$2" ;;
      *) cp "$src" "$2" ;;
    esac
  }
  sha256_of() { printf 'aa\n'; }

  set +e
  install_prebuilt v1.0.0 >/dev/null 2>&1
  rc=$?
  set -e
  [ "$rc" -eq 10 ]
  [ -e "$LIBEXEC_DIR/pmd.release" ]
  [ -e "$LIBEXEC_DIR/pmtui.release" ]
)

# THE PROBE'S OWN FOOTGUN. `pmd` answers both `--help` and `--version`, but `pmtui` before 0.3.31
# rejects `--version` with exit 2 — so probing with `--version` would reject every such release and
# send those installs to a source build. This pins the real binaries' contract so the probe cannot regress to
# a flag only one of them accepts.
test_a_binary_without_a_version_flag_still_installs() (
  OS=linux
  ARCH=amd64
  QUIET=1
  local work src marker
  work="$(mktemp -d)"
  src="$(stage_fake_release "$work" \
    'exit 0' \
    'case "$1" in --help) exit 0 ;; *) echo "pmtui: unknown argument" >&2; exit 2 ;; esac')"
  LIBEXEC_DIR="$work/libexec"
  download() {
    case "$2" in
      *checksums.txt) printf 'aa  pmtui_1.0.0_linux_amd64.tar.gz\n' >"$2" ;;
      *) cp "$src" "$2" ;;
    esac
  }
  sha256_of() { printf 'aa\n'; }

  marker="$(install_prebuilt v1.0.0)"
  [ "$marker" = "v1.0.0" ]
  [ -x "$LIBEXEC_DIR/pmd" ]
  [ -x "$LIBEXEC_DIR/pmtui" ]
)

# A RATE LIMIT IS NOT AN ABSENCE. The REST API allows 60 unauthenticated calls an hour per IP, so a
# shared office or cloud NAT exhausts it for everyone behind it. Reading only that endpoint made a
# 403 indistinguishable from "this repo has no releases": the installer announced the latter and
# spent minutes compiling, with a working binary published the whole time. Measured — the API
# returned 403 from this host while the redirect resolved the tag.
test_latest_tag_separates_absent_from_unreachable() (
  QUIET=1
  local rc

  # Found: the redirect lands on /releases/tag/<tag>.
  latest_tag_url() { printf 'https://github.com/o/r/releases/tag/v9.9.9\n'; }
  [ "$(latest_tag)" = "v9.9.9" ]

  # Genuinely none: the redirect lands on the releases index instead.
  latest_tag_url() { printf 'https://github.com/o/r/releases\n'; }
  latest_tag_api() { return 1; }
  set +e
  latest_tag >/dev/null
  rc=$?
  set -e
  [ "$rc" -eq 10 ]

  # Could not ask at all: no redirect, and the API fails too (a 403 body carries no tag_name).
  latest_tag_url() { return 1; }
  latest_tag_api() { printf '%s\n' '{"message":"API rate limit exceeded"}'; }
  set +e
  latest_tag >/dev/null
  rc=$?
  set -e
  [ "$rc" -eq 1 ]

  # And the API still answers when the redirect is the thing that broke.
  latest_tag_url() { return 1; }
  latest_tag_api() { printf '%s\n' '{"tag_name": "v1.2.3"}'; }
  [ "$(latest_tag)" = "v1.2.3" ]
)

# BOTH network calls in `latest_tag` must be time-capped, because the dashboard's Settings row runs
# `--check` inline on its event loop: an unbounded wait there is a pmtui that has stopped repainting
# with nothing on screen to say why. `fetch` is deliberately NOT capped — it also downloads
# tarballs, and `curl -m` limits TOTAL time, which would abort a slow but healthy download.
test_the_release_lookup_cannot_wait_forever() (
  local body
  for fn in latest_tag_url latest_tag_api; do
    body="$(declare -f "$fn")"
    case "$body" in
      *"-m 10"*) ;;
      *) printf 'FAIL: %s does not cap its curl request\n' "$fn" >&2; return 1 ;;
    esac
    case "$body" in
      *"--timeout=10"*) ;;
      *) printf 'FAIL: %s does not cap its wget request\n' "$fn" >&2; return 1 ;;
    esac
  done
  case "$(declare -f fetch)" in
    *-m*) printf 'FAIL: fetch caps total time, which would abort a slow download\n' >&2; return 1 ;;
  esac
)

# THE BUG THIS PINS. `write_manifest` copies `${BASH_SOURCE[0]}` over the stored script, which is a
# no-op when the stored script is what is running — so an update launched by the wrappers (or by the
# dashboard's Updates row) left the copy frozen at whatever version first installed the machine.
# Measured on a real machine: binaries at v0.1.5, stored script too old to understand `--check`,
# and `--update --if-newer` answering "Already up to date" without touching it. Forever.
test_an_update_refreshes_the_stored_copy_of_the_installer() (
  local dir staged
  dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' EXIT
  STATE_DIR="$dir/state"
  mkdir -p "$STATE_DIR"
  printf '%s\n' "an old installer that cannot answer --check" > "$STATE_DIR/install.sh"

  # Stand in for the network: `download` is the one seam `refresh_self` reaches it through.
  download() { printf '%s\n' 'install_binary() { :; }' 'latest_tag() { :; }' > "$2"; }
  refresh_self v9.9.9
  grep -q '^install_binary()' "$STATE_DIR/install.sh" || {
    printf 'FAIL: the stored installer was not refreshed\n' >&2; return 1; }
  [ -x "$STATE_DIR/install.sh" ] || { printf 'FAIL: not executable\n' >&2; return 1; }

  # A FAILED download must leave the working script alone — a machine with no installer at all is
  # worse than one with an old installer.
  printf '%s\n' 'install_binary() { :; }' 'latest_tag() { :; }' 'marker=keep' > "$STATE_DIR/install.sh"
  download() { return 1; }
  refresh_self v9.9.9
  grep -q 'marker=keep' "$STATE_DIR/install.sh" || {
    printf 'FAIL: a failed download destroyed the installer\n' >&2; return 1; }

  # So must a download that is NOT this installer: a proxy error page is a 200 with a body.
  download() { printf '%s\n' '<html>404</html>' > "$2"; }
  refresh_self v9.9.9
  grep -q 'marker=keep' "$STATE_DIR/install.sh" || {
    printf 'FAIL: an error page replaced the installer\n' >&2; return 1; }

  # And no staging file is left behind on any of those paths.
  staged="$(find "$STATE_DIR" -name 'install.sh.new.*' | head -n1)"
  [ -z "$staged" ] || { printf 'FAIL: left a staging file: %s\n' "$staged" >&2; return 1; }
)

# `--if-newer` RETURNS before `do_install`, so a refresh placed after it would never run on the one
# path that matters: current binaries, stale script.
test_the_self_refresh_runs_before_the_up_to_date_shortcut() (
  local body
  body="$(declare -f do_update)"
  case "$body" in
    *refresh_self*) ;;
    *) printf 'FAIL: do_update never refreshes the stored installer\n' >&2; return 1 ;;
  esac
  # Textual ORDER, because the shortcut is a `return`: whatever comes after it is unreachable.
  case "${body%%IF_NEWER*}" in
    *refresh_self*) ;;
    *) printf 'FAIL: the refresh is behind the --if-newer shortcut\n' >&2; return 1 ;;
  esac
)

# THE STORED INSTALLER COMES FROM A RELEASE, NOT FROM `main`.
#
# `refresh_self` defaulted to the branch, so every ordinary update wrote UNRELEASED installer code
# onto the machine and then installed the released binaries with it — anything merged to `main`
# reached users before a release said it was ready, and this script is the authority on versions.
# The tag must also be resolved ONCE: asking twice is a second answer to "what is newest?" that can
# disagree with the one that installs, and an extra request on the path the dashboard runs.
test_an_update_refreshes_itself_from_the_resolved_release() (
  local dir
  dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' EXIT
  STATE_DIR="$dir/state"
  mkdir -p "$STATE_DIR"
  printf 'v1.0.0\n' >"$STATE_DIR/version"
  IF_NEWER=1
  QUIET=1
  REQ_VERSION=""
  detect_platform() { :; }
  do_install() { printf 'installed\n'; }
  asked=""
  local probe="$dir/lookups"
  : >"$probe"
  refresh_self() { asked="${1-<none>}"; }
  # `latest_tag` runs inside a command substitution, which is a SUBSHELL — a counter variable
  # bumped in there never comes back, so the tally is kept in a file.
  latest_tag() { printf 'x\n' >>"$probe"; printf 'v2.0.0\n'; }

  do_update >/dev/null

  [ "$asked" = "v2.0.0" ] || {
    printf 'FAIL: refreshed from %s, not the resolved release\n' "$asked" >&2
    return 1
  }
  [ "$(wc -l <"$probe")" -eq 1 ] || {
    printf 'FAIL: resolved the latest tag %s times, not once\n' "$(wc -l <"$probe")" >&2
    return 1
  }

  # AN EXPLICIT --version IS THE REF. No lookup at all, and the stored script comes from the tag
  # being installed rather than from whatever is newest.
  REQ_VERSION="v0.9.0"
  asked=""
  : >"$probe"
  do_update >/dev/null
  [ "$asked" = "v0.9.0" ] || {
    printf 'FAIL: --version refreshed from %s\n' "$asked" >&2
    return 1
  }
  [ ! -s "$probe" ] || {
    printf 'FAIL: --version still asked GitHub what is newest\n' >&2
    return 1
  }

  # AN UNREACHABLE GITHUB STILL REFRESHES. Falling back to the branch is worse than a release and
  # better than being stuck with a script too old to answer `--check` — which is the bug the
  # unconditional refresh exists for. `<none>` is this stub's word for "called with no argument".
  REQ_VERSION=""
  asked=""
  latest_tag() { return 1; }
  do_update >/dev/null
  [ "$asked" = "<none>" ] || {
    printf 'FAIL: an unreachable lookup passed %s instead of falling back\n' "$asked" >&2
    return 1
  }

  # A SOURCE INSTALL TRACKS A BRANCH, so it skips the release lookup entirely and `main` is right.
  printf 'source@abc123\n' >"$STATE_DIR/version"
  asked=""
  : >"$probe"
  latest_tag() { printf 'x\n' >>"$probe"; printf 'v2.0.0\n'; }
  do_update >/dev/null
  [ ! -s "$probe" ] || {
    printf 'FAIL: a source install asked for a release tag\n' >&2
    return 1
  }
  [ "$asked" = "<none>" ] || {
    printf 'FAIL: a source install refreshed from %s\n' "$asked" >&2
    return 1
  }
)

test_wrappers_are_valid_and_leave_no_staging_file() (
  local dir
  dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' EXIT
  BIN_DIR="$dir/bin"
  LIBEXEC_DIR="$dir/libexec"
  STATE_DIR="$dir/state"
  CACHE_DIR="$dir/cache"
  mkdir -p "$BIN_DIR" "$LIBEXEC_DIR" "$STATE_DIR"
  write_wrappers
  bash -n "$BIN_DIR/pmd" "$BIN_DIR/pmtui"
  [ ! -e "$BIN_DIR/pmd.new.$$" ]
  [ ! -e "$BIN_DIR/pmtui.new.$$" ]
)

test_wrapper_reclaims_a_dead_update_lock() (
  local dir
  dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' EXIT
  BIN_DIR="$dir/bin"
  LIBEXEC_DIR="$dir/libexec"
  STATE_DIR="$dir/state"
  CACHE_DIR="$dir/cache"
  mkdir -p "$BIN_DIR" "$LIBEXEC_DIR" "$STATE_DIR" "$CACHE_DIR/update.lock"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$LIBEXEC_DIR/pmd"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$LIBEXEC_DIR/pmtui"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$STATE_DIR/install.sh"
  chmod +x "$LIBEXEC_DIR/pmd" "$LIBEXEC_DIR/pmtui" "$STATE_DIR/install.sh"
  printf '99999999\n' >"$CACHE_DIR/update.lock/pid"
  write_wrappers

  "$BIN_DIR/pmd"
  for _ in $(seq 1 100); do
    [ -f "$CACHE_DIR/last-update-check" ] && [ ! -e "$CACHE_DIR/update.lock" ] && break
    sleep 0.02
  done
  [ -f "$CACHE_DIR/last-update-check" ]
  [ ! -e "$CACHE_DIR/update.lock" ]
)

test_local_checkout_refuses_an_unmatched_version() (
  QUIET=1
  set +e
  marker="$(build_from_source v0.0.0-does-not-exist 2>/dev/null)"
  rc=$?
  set -e
  [ "$rc" -ne 0 ]
  [ -z "$marker" ]
)

# macOS ships bash 3.2, which under a UTF-8 locale reads the bytes of a following non-ASCII
# character as part of a variable NAME: `"at $src…"` expands `$src\xe2`, and `set -u` aborts the
# install with `src?: unbound variable`. Every source build on a Mac hit it, including the
# wrapper's daily auto-update. A name followed by non-ASCII text must be braced: `${src}…`.
test_no_variable_is_followed_by_non_ascii_text() (
  hits="$(LC_ALL=C grep -n '\$[A-Za-z_][A-Za-z0-9_]*[^ -~[:space:]]' "$ROOT/install.sh" || true)"
  if [ -n "$hits" ]; then
    printf 'brace these variables, e.g. ${src}…:\n%s\n' "$hits" >&2
    return 1
  fi
)

# `--check` answers the dashboard's Settings row, so its THREE outcomes have to stay apart.
# `latest_tag` already separates them by exit code (0 found / 10 nothing published / 1 could not
# ask), and flattening that into "no update" would tell the human they are current when the truth
# is that GitHub was unreachable.
test_check_reports_current_and_latest() (
  QUIET=1
  STATE_DIR="$(mktemp -d)"
  printf 'v0.1.2\n' >"$STATE_DIR/version"
  latest_tag() { printf 'v0.1.6\n'; }

  out="$(do_check)"
  [ "$?" -eq 0 ]
  printf '%s\n' "$out" | grep -qx 'current=v0.1.2'
  printf '%s\n' "$out" | grep -qx 'latest=v0.1.6'
  rm -rf "$STATE_DIR"
)

test_check_reports_an_unknown_current_version() (
  QUIET=1
  STATE_DIR="$(mktemp -d)"   # no version marker: never installed by the installer
  latest_tag() { printf 'v0.1.6\n'; }

  out="$(do_check)"
  [ "$?" -eq 0 ]
  printf '%s\n' "$out" | grep -qx 'current='
  printf '%s\n' "$out" | grep -qx 'latest=v0.1.6'
  rm -rf "$STATE_DIR"
)

test_check_distinguishes_unreachable_from_no_releases() (
  QUIET=1
  STATE_DIR="$(mktemp -d)"
  printf 'v0.1.2\n' >"$STATE_DIR/version"

  # GitHub answered: nothing published.
  latest_tag() { return 10; }
  set +e
  out="$(do_check)"
  rc=$?
  set -e
  [ "$rc" -eq 10 ]
  printf '%s\n' "$out" | grep -qx 'latest='

  # GitHub could not be asked at all — NOT the same answer.
  latest_tag() { return 1; }
  set +e
  out="$(do_check)"
  rc=$?
  set -e
  [ "$rc" -eq 1 ]
  printf '%s\n' "$out" | grep -qx 'latest='
  rm -rf "$STATE_DIR"
)

test_skills_install_runs_npx_pinned_to_the_release
test_skills_install_never_fails_without_npx_or_on_an_npx_error
test_skills_install_gives_up_on_a_hung_npx
test_a_bad_skills_timeout_falls_back_to_120
test_an_up_to_date_update_still_installs_the_skills
test_checksum_mismatch_is_fatal
test_a_release_before_the_rename_is_found_under_the_old_asset_name
test_missing_both_asset_names_is_the_fallback
test_the_version_marker_is_adopted_from_the_legacy_state_dir
test_check_reports_current_and_latest
test_check_reports_an_unknown_current_version
test_check_distinguishes_unreachable_from_no_releases
test_a_binary_that_cannot_run_falls_back_to_source
test_a_binary_without_a_version_flag_still_installs
test_an_install_invalidates_a_displaced_backup
test_a_refused_release_keeps_the_displaced_backup
test_latest_tag_separates_absent_from_unreachable
test_the_release_lookup_cannot_wait_forever
test_an_update_refreshes_the_stored_copy_of_the_installer
test_the_self_refresh_runs_before_the_up_to_date_shortcut
test_an_update_refreshes_itself_from_the_resolved_release
test_wrappers_are_valid_and_leave_no_staging_file
test_wrapper_reclaims_a_dead_update_lock
test_local_checkout_refuses_an_unmatched_version
test_no_variable_is_followed_by_non_ascii_text
# A long-running holder is NAMED, and a fresh one is not. The install is ETXTBSY-safe on purpose, so
# a role holder keeps its old code for its process life - measured on a live fleet as five failed
# scheduled firings behind a broker that predated the binary. Killing it from here is not safe (a
# claim precedes every side effect), so the contract is that it REPORTS.
test_a_long_running_holder_is_named_and_a_fresh_one_is_not() (
  bash -c 'exec -a "pmtui broker --drain" sleep 30' &
  young=$!
  trap 'kill "$young" 2>/dev/null' EXIT
  sleep 0.3

  said="$(report_stale_holders 2>&1 || true)"
  case "$said" in
    *"$young"*) printf 'FAIL: a freshly started holder was reported: %s\n' "$said" >&2; exit 1 ;;
  esac

  # And the hours/days shape IS reported: `ps` is stubbed, because a test cannot age a process.
  ps() {
    case "$*" in
      *etime*) printf '  02:36:02\n' ;;
      *) command ps "$@" ;;
    esac
  }
  said="$(report_stale_holders 2>&1 || true)"
  case "$said" in
    *"02:36:02"*) ;;
    *) printf 'FAIL: an hours-old holder was not named: %s\n' "$said" >&2; exit 1 ;;
  esac
  case "$said" in
    *"kill $young"*) ;;
    *) printf 'FAIL: the remedy does not name the pid: %s\n' "$said" >&2; exit 1 ;;
  esac
)

# A machine without `pgrep` gets no note rather than an error, which is what it got before this
# existed.
test_no_pgrep_is_silent_rather_than_a_failure() (
  command() { if [ "$2" = pgrep ]; then return 1; fi; builtin command "$@"; }
  said="$(report_stale_holders 2>&1)" || { printf 'FAIL: it failed without pgrep\n' >&2; exit 1; }
  [ -z "$said" ] || { printf 'FAIL: it spoke without pgrep: %s\n' "$said" >&2; exit 1; }
)

test_a_long_running_holder_is_named_and_a_fresh_one_is_not
test_no_pgrep_is_silent_rather_than_a_failure
printf 'install.sh tests: ok\n'
