#!/usr/bin/env bash
#
# pmtui installer — pmd (daemon) + pmtui (dashboard)
#
#   Install / update to the latest release (or build from source if there are
#   no prebuilt binaries for your platform yet):
#
#     curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash
#
#   Pass flags after `-s --`, e.g. force a source build:
#
#     curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash -s -- --from-source
#
# Subcommands / flags:
#   (default)            install (or reinstall) the latest version
#   --update             update to the latest version (alias: `update`)
#   --check              print `current=<tag>` and `latest=<tag>` and change nothing (alias: `check`)
#   --uninstall          remove everything this installer put on disk (alias: `uninstall`)
#   --version <tag>      install a specific release tag, e.g. --version v0.1.0
#   --dir <path>         directory for the `pmd`/`pmtui` commands (default: ~/.local/bin)
#   --from-source        always build from source with cargo (never download prebuilt)
#   --no-wrapper         install the real binaries directly (disables auto-update-on-open)
#   --if-newer           (with --update) do nothing unless a newer version is available
#   --quiet              minimal output (used by the background auto-update check)
#   -y, --non-interactive  never prompt; assume "yes"
#   -h, --help           show this help
#
# Auto-update: unless installed with --no-wrapper, the `pmd`/`pmtui` commands are
# thin wrappers that, at most once a day, kick off a background update check and
# then run the real binary immediately (opening is never blocked). Opt out with
# PMTUI_NO_UPDATE=1 in your environment.
#
# This whole script is wrapped in main() so `curl | bash` reads it fully before
# running — a half-read pipe can otherwise execute a truncated script.

set -uo pipefail

# ------------------------------------------------------------------ constants
REPO="hung-phan/pmtui"
# This name is the RELEASE ASSET name ("${APP}_${ver}_${OS}_${ARCH}.tar.gz") and the
# libexec/state/cache directory name, so it is not prose and a text replace is not a rename.
APP="pmtui"
# WHAT EVERY INSTALL BEFORE THE RENAME USED, kept because an installed copy self-updates by
# fetching its asset BY NAME: publishing only the new name would send every such install to a 404
# and stop it updating with no error at all. `install_prebuilt` falls back to this asset and
# `release.yml` keeps publishing it, so an old script reaches a new release and a new script
# reaches an old one. The directories move forward instead: `adopt_legacy_state` carries the
# version marker over so `--check` keeps answering across the move.
# → `docs/decisions.md`, "the installed name becomes the project name, in two releases".
LEGACY_APP="agent-manager"
BINS="pmd pmtui"

# Overridable install locations (env wins over defaults; --dir wins over env).
# `AGENT_MANAGER_*` IS STILL READ: it is a documented surface that people have in shell profiles
# and CI, and a rename that silently ignores it would move an override'd install back to $HOME.
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CACHE_HOME="${XDG_CACHE_HOME:-$HOME/.cache}"
BIN_DIR="${PMTUI_BIN_DIR:-${AGENT_MANAGER_BIN_DIR:-$HOME/.local/bin}}"
LIBEXEC_DIR="${PMTUI_LIBEXEC:-${AGENT_MANAGER_LIBEXEC:-$HOME/.local/libexec/$APP}}"
STATE_DIR="$DATA_HOME/$APP"
CACHE_DIR="$CACHE_HOME/$APP"
LEGACY_LIBEXEC_DIR="$HOME/.local/libexec/$LEGACY_APP"
LEGACY_STATE_DIR="$DATA_HOME/$LEGACY_APP"
LEGACY_CACHE_DIR="$CACHE_HOME/$LEGACY_APP"

# ------------------------------------------------------------------ arg state
ACTION="install"
REQ_VERSION=""      # explicit tag, or empty for "latest"
FROM_SOURCE=0
NO_WRAPPER=0
IF_NEWER=0
QUIET=0
ASSUME_YES=0

# --------------------------------------------------------------------- output
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  C_RED=$'\033[31m'; C_GRN=$'\033[32m'; C_YEL=$'\033[33m'
  C_BLU=$'\033[34m'; C_DIM=$'\033[2m'; C_BLD=$'\033[1m'; C_RST=$'\033[0m'
else
  C_RED=""; C_GRN=""; C_YEL=""; C_BLU=""; C_DIM=""; C_BLD=""; C_RST=""
fi

info() { [ "$QUIET" -eq 1 ] || printf '%s\n' "${C_BLU}::${C_RST} $*"; }
ok()   { [ "$QUIET" -eq 1 ] || printf '%s\n' "${C_GRN}✓${C_RST} $*"; }
warn() { printf '%s\n' "${C_YEL}!${C_RST} $*" >&2; }
die()  { printf '%s\n' "${C_RED}✗ $*${C_RST}" >&2; exit 1; }

banner() {
  [ "$QUIET" -eq 1 ] && return 0
  printf '%s\n' "${C_BLD}${C_BLU}"
  printf '%s\n' "  ┌───────────────────────────────────────────────┐"
  printf '%s\n' "  │   pmtui installer · dashboard and daemon      │"
  printf '%s\n' "  └───────────────────────────────────────────────┘"
  printf '%s\n' "${C_RST}"
}

# Read a line from the real terminal even when the script is piped from curl.
prompt_read() { # prompt_read <varname> <prompt>
  local __var="$1" __prompt="$2" __ans=""
  if [ "$ASSUME_YES" -eq 1 ] || [ ! -r /dev/tty ]; then
    printf -v "$__var" '%s' ""
    return 0
  fi
  printf '%s' "$__prompt" >/dev/tty
  IFS= read -r __ans </dev/tty || __ans=""
  printf -v "$__var" '%s' "$__ans"
}

confirm() { # confirm <prompt>  -> 0 if yes
  [ "$ASSUME_YES" -eq 1 ] && return 0
  local reply=""
  prompt_read reply "$1 [y/N] "
  case "$reply" in [yY]|[yY][eE][sS]) return 0 ;; *) return 1 ;; esac
}

have() { command -v "$1" >/dev/null 2>&1; }

# ------------------------------------------------------------------- download
# fetch <url>  -> body on stdout (fails on HTTP errors)
fetch() {
  if have curl; then curl -fsSL "$1"
  elif have wget; then wget -qO- "$1"
  else die "need curl or wget to download"
  fi
}

# download <url> <dest>  -> 0 on success (fails on HTTP errors)
download() {
  if have curl; then curl -fsSL -o "$2" "$1"
  elif have wget; then wget -qO "$2" "$1"
  else die "need curl or wget to download"
  fi
}

sha256_of() { # sha256_of <file> -> bare hex hash
  if have sha256sum; then sha256sum "$1" | awk '{print $1}'
  elif have shasum; then shasum -a 256 "$1" | awk '{print $1}'
  else die "need sha256sum or shasum to verify downloads"
  fi
}

# ------------------------------------------------------------------- platform
detect_platform() {
  local os arch
  os="$(uname -s | tr '[:upper:]' '[:lower:]')"
  case "$os" in
    linux)  OS="linux" ;;
    darwin) OS="darwin" ;;
    *) die "unsupported OS: $os (only linux and macOS are supported)" ;;
  esac
  arch="$(uname -m)"
  case "$arch" in
    x86_64|amd64)  ARCH="amd64" ;;
    arm64|aarch64) ARCH="arm64" ;;
    *) die "unsupported architecture: $arch (only amd64/arm64)" ;;
  esac
  IS_WSL=0
  if grep -qiE 'microsoft|wsl' /proc/version 2>/dev/null || [ -n "${WSL_DISTRO_NAME:-}" ]; then
    IS_WSL=1
  fi
}

# latest_tag -> release tag on stdout, or empty if there are no releases
# Where `releases/latest` redirects to. A repository WITH releases lands on
# `/releases/tag/<tag>`; one with none lands on `/releases`. Plain HTTP, not the REST API, so it is
# not subject to the API's unauthenticated hourly limit.
# BOUNDED on purpose. The dashboard's Settings row runs `--check` inline on its event loop, so an
# unbounded wait here would read on screen as a frozen pmtui. Ten seconds is generous for one
# redirect and still short enough that a dead network feels like an answer rather than a hang; the
# caller treats the failure as "could not reach GitHub", which is the truth.
latest_tag_url() {
  if have curl; then curl -fsSL -m 10 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest"
  elif have wget; then wget -qO /dev/null --timeout=10 --tries=1 --max-redirect=5 "https://github.com/$REPO/releases/latest" 2>&1 \
    | sed -nE 's#^Location: (https://[^ ]*).*#\1#p' | tail -n1
  else die "need curl or wget to download"
  fi
}

# The REST API fallback for `latest_tag`, on stdout.
#
# BOUNDED LIKE ITS SIBLING, and a separate function for exactly that reason: this used to call the
# unbounded `fetch`, which left the ten-second cap above covering only HALF the path — a blackholed
# network got ten seconds for the redirect and then waited forever on the API, so `--check` could
# hang the dashboard that runs it. `fetch` itself must stay unbounded: it also downloads tarballs,
# and `curl -m` caps TOTAL time, which would abort a slow but perfectly healthy download.
latest_tag_api() {
  local url="https://api.github.com/repos/$REPO/releases/latest"
  if have curl; then curl -fsSL -m 10 "$url"
  elif have wget; then wget -qO- --timeout=10 --tries=1 "$url"
  else die "need curl or wget to download"
  fi
}

# Refresh `$STATE_DIR/install.sh` from the published script.
#
# WHY THIS IS NOT just the `cp` in `write_manifest`: when the wrappers (or the dashboard's Updates
# row) run `bash $STATE_DIR/install.sh --update`, `${BASH_SOURCE[0]}` IS that path, so the copy was
# skipped — correctly, since copying a file onto itself is nothing — and the stored script stayed
# frozen at whatever version first installed the machine. Binaries updated for months while the
# script did not, which is how a machine ended up unable to answer `--check` while running current
# binaries. A stale copy of ourselves is its own bug, so it gets its own fix.
#
# Staged then renamed, like `install_binary`: an atomic same-filesystem rename never truncates the
# live path, and the shell executing this file keeps its own inode. FAIL-OPEN throughout — a failed
# refresh must leave a working installer in place, because the alternative is a machine with no way
# to install anything.
#
# CALL IT WITH A TAG. `main` is only the fallback for a caller that could not resolve one (and the
# right ref for a source install, which tracks a branch): defaulting to it meant every ordinary
# update stored UNRELEASED installer code, so anything merged to the branch reached users before a
# release said it was ready. `do_update` resolves the tag first and passes it.
refresh_self() { # refresh_self [tag]
  local ref="${1:-main}" staged="$STATE_DIR/install.sh.new.$$"
  mkdir -p "$STATE_DIR" 2>/dev/null || return 0
  download "https://raw.githubusercontent.com/$REPO/$ref/install.sh" "$staged" 2>/dev/null || {
    rm -f "$staged" 2>/dev/null
    return 0
  }
  # Verify it IS this installer before trusting it: a proxy error page or a truncated download is a
  # 200 with a body, and replacing a working script with one of those would be the worst outcome
  # here. Structural markers, not a version string — those are what every release has in common.
  if grep -q '^install_binary()' "$staged" && grep -q '^latest_tag()' "$staged"; then
    chmod +x "$staged" 2>/dev/null
    mv -f "$staged" "$STATE_DIR/install.sh" 2>/dev/null || rm -f "$staged" 2>/dev/null
  else
    rm -f "$staged" 2>/dev/null
  fi
  return 0
}

# The newest published release tag on stdout.
#
# Exit status SEPARATES THREE OUTCOMES, because conflating them lied to the user: 0 = found,
# 10 = GitHub answered and there are no releases, 1 = GitHub could not be asked at all.
#
# This used to read the REST API alone. That endpoint allows 60 unauthenticated calls an hour PER
# IP, so one shared office or cloud NAT exhausts it for everyone behind it — and the empty reply
# was indistinguishable from "no releases". The script then announced "No published releases
# found" and spent minutes building from source, both of which were false, with a perfectly good
# binary published the whole time. Measured here: the API returned HTTP 403 while the redirect
# resolved the tag fine.
latest_tag() {
  local url tag
  if url="$(latest_tag_url)" && [ -n "$url" ]; then
    case "$url" in
      */releases/tag/*)
        printf '%s\n' "${url##*/releases/tag/}"
        return 0
        ;;
      */releases|*/releases/)
        return 10 # asked, answered: this repository has published nothing
        ;;
    esac
  fi
  # The redirect did not resolve (old wget, a proxy that rewrites it). Try the API, which may well
  # be throttled — but a throttled API is still worth asking before giving up.
  tag="$(latest_tag_api 2>/dev/null \
    | grep -m1 '"tag_name"' \
    | sed -E 's/.*"tag_name" *: *"([^"]+)".*/\1/')"
  [ -n "$tag" ] || return 1
  printf '%s\n' "$tag"
}

# ------------------------------------------------------------ argument parser
parse_args() {
  while [ $# -gt 0 ]; do
    case "$1" in
      install)           ACTION="install" ;;
      update|--update)   ACTION="update" ;;
      check|--check)     ACTION="check" ;;
      uninstall|--uninstall) ACTION="uninstall" ;;
      --version)         shift; REQ_VERSION="${1:-}"; [ -n "$REQ_VERSION" ] || die "--version needs a tag" ;;
      --dir)             shift; BIN_DIR="${1:-}"; [ -n "$BIN_DIR" ] || die "--dir needs a path" ;;
      --from-source)     FROM_SOURCE=1 ;;
      --no-wrapper)      NO_WRAPPER=1 ;;
      --if-newer)        IF_NEWER=1 ;;
      --quiet)           QUIET=1 ;;
      -y|--non-interactive) ASSUME_YES=1 ;;
      -h|--help)         usage; exit 0 ;;
      *) die "unknown argument: $1 (try --help)" ;;
    esac
    shift
  done
}

usage() {
  sed -n '3,45p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//' || cat <<'EOF'
pmtui installer — see the header of install.sh for full usage.
Common: install (default) | --update | --uninstall | --from-source | --help
EOF
}

# ----------------------------------------------------------------- toolchains
ensure_tmux() {
  have tmux && return 0
  warn "tmux is not installed — pmd and pmtui drive agents over tmux and need it at runtime."
  case "$OS" in
    darwin) warn "install it with:  brew install tmux" ;;
    linux)  warn "install it with your package manager, e.g.  sudo apt-get install tmux  /  sudo dnf install tmux" ;;
  esac
}

ensure_build_deps() {
  have git   || die "building from source needs git — install it and re-run"
  have cargo || die "building from source needs the Rust toolchain (cargo) — see https://rustup.rs and re-run"
}

# --------------------------------------------------------------- install core
umask 022
TMPDIR_INSTALL=""
cleanup() { [ -n "$TMPDIR_INSTALL" ] && rm -rf "$TMPDIR_INSTALL" 2>/dev/null || true; }
trap cleanup EXIT INT TERM

# Install a binary by staging it NEXT TO the destination, then renaming — so the
# final step is a true same-filesystem atomic rename(2): it never truncates the live
# path, leaves no ENOENT window, and is ETXTBSY-safe (a running process keeps its old
# inode). The build/extract source may live on another filesystem (e.g. /tmp), where a
# bare `mv` would be a non-atomic copy — hence staging on the destination fs first. A
# failed move aborts (die) instead of being silently recorded as a successful install.
install_binary() { # install_binary <src> <dest>
  local staged="$2.new.$$"
  cp "$1" "$staged" && chmod +x "$staged" && mv -f "$staged" "$2" \
    || { rm -f "$staged" 2>/dev/null; die "failed to install $2"; }
}

# Try prebuilt binaries from GitHub Releases. Echoes the installed tag on success;
# returns 1 (no output) to signal "fall back to source".
install_prebuilt() { # install_prebuilt <tag>
  local tag="$1" ver asset url tar sums name got_asset=""
  ver="${tag#v}"
  TMPDIR_INSTALL="$(mktemp -d)"
  sums="$TMPDIR_INSTALL/checksums.txt"

  # EVERY RELEASE A TAG COULD BE, newest name first. A tag published before the rename carries
  # only `$LEGACY_APP`, and asking for `$APP` there answers 404 — which `download` reports as "no
  # prebuilt binary for this platform", a true statement about the wrong thing that would send a
  # perfectly good install to a source build. So the absence of one name is not an answer until
  # both are missing.
  for name in "$APP" "$LEGACY_APP"; do
    asset="${name}_${ver}_${OS}_${ARCH}.tar.gz"
    url="https://github.com/$REPO/releases/download/$tag/$asset"
    tar="$TMPDIR_INSTALL/$asset"
    info "Downloading $asset ($tag)…" >&2
    if download "$url" "$tar"; then
      got_asset="$asset"
      break
    fi
    rm -f "$tar" 2>/dev/null || true
  done
  if [ -z "$got_asset" ]; then
    info "No prebuilt binary for ${OS}/${ARCH} at $tag." >&2
    return 10
  fi
  asset="$got_asset"
  tar="$TMPDIR_INSTALL/$asset"

  # Fail closed: we must be able to fetch checksums.txt AND match this asset.
  if ! download "https://github.com/$REPO/releases/download/$tag/checksums.txt" "$sums"; then
    die "downloaded $asset but could not fetch checksums.txt — refusing to install an unverified binary"
  fi
  local want got
  want="$(grep -E "[ *]${asset}\$" "$sums" | awk '{print $1}' | head -n1)"
  [ -n "$want" ] || die "$asset is not listed in checksums.txt — refusing to install an unverified binary"
  got="$(sha256_of "$tar")"
  [ "$want" = "$got" ] || die "checksum mismatch for $asset (expected $want, got $got) — refusing to install a tampered/corrupt binary"
  ok "Verified SHA-256 for $asset" >&2

  tar -xzf "$tar" -C "$TMPDIR_INSTALL" || die "failed to extract $asset"

  # VERIFY, DO NOT PREDICT — and verify BEFORE installing anything.
  #
  # A tarball built for the right OS and architecture can still be unable to run here. A binary
  # linked against a newer glibc than this machine provides dies with `version GLIBC_x.yz not
  # found`, and every check above passes: the download succeeded, the checksum matched, the
  # architecture is right. The install then reports success and leaves the user with commands that
  # cannot start — which is worse than building from source, because it looks like it worked.
  #
  # Predicting it would mean parsing `ldd --version` and comparing it against a floor this script
  # cannot see, for every libc a host might have. Asking the binary to run answers the only
  # question that matters, in one line, and catches a wrong architecture, a missing shared library
  # and a truncated archive with the same check.
  #
  # Both binaries are proved in the temp directory before either is installed, so a release that
  # cannot run on this machine never reaches $LIBEXEC_DIR and never replaces a working install.
  # `--help`, not `--version`: `pmtui` releases before 0.3.31 reject `--version` with exit 2, so
  # probing with it would send every such install to a source build. Both binaries answer
  # `--help` with status 0, and a binary that cannot load its interpreter never gets that far.
  local b path why
  for b in $BINS; do
    path="$(prebuilt_binary "$b" "$asset")"
    chmod +x "$path" 2>/dev/null || true
    if ! "$path" --help >/dev/null 2>&1; then
      why="$("$path" --help 2>&1 | head -n1)"
      warn "the prebuilt $b for ${OS}/${ARCH} cannot run on this machine"
      [ -n "$why" ] && info "  $why" >&2
      return 10
    fi
  done
  ok "Prebuilt binaries run on this machine" >&2

  mkdir -p "$LIBEXEC_DIR"
  for b in $BINS; do
    install_binary "$(prebuilt_binary "$b" "$asset")" "$LIBEXEC_DIR/$b"
  done
  drop_displaced_backups
  printf '%s\n' "$tag"
}

# A DISPLACED BACKUP IS STALE THE MOMENT THIS INSTALLER REPLACES THE PAIR.
#
# `scripts/link-release.sh --replace-installed` moves the installed binaries aside as
# `<name>.release` so the launchers run a working copy, and `--restore-installed` puts them back.
# Meanwhile the launchers auto-update once a day, straight into $LIBEXEC_DIR. So an update that lands
# while a working copy is in place leaves a backup of the version BEFORE it, and restoring that
# backup silently downgrades the commands while `$STATE_DIR/version` still names the newer tag:
# `--check` then reports current=latest and `--update --if-newer` does nothing, so nothing on the
# machine can see it. Reproduced by `pmtui-codex` with real release binaries and a real daily
# launcher update: both binaries back at 0.4.12, `current=latest=v0.5.0`, "Already up to date".
#
# Dropping the backups HERE is the fix, because this is the only place that knows a replacement
# actually happened. Comparing the live and backup versions instead would refuse the ORDINARY
# restore, which goes backwards by design — from a newer working build to the older installed
# release — and comparing bytes cannot help either: in that test the working copy and the updated
# release were byte-identical 0.5.0 binaries, so nothing in the files says which install owns them.
# A no-op `--check` or `--update --if-newer` installs nothing and so touches no backup.
# → docs/decisions.md, "an install invalidates a displaced backup, because only the installer knows".
drop_displaced_backups() {
  local b
  for b in $BINS; do
    [ -e "$LIBEXEC_DIR/$b.release" ] || continue
    rm -f "$LIBEXEC_DIR/$b.release" 2>/dev/null \
      && info "dropped the stale $b.release a working copy had displaced" >&2
  done
}

# Locate one binary inside the extracted release archive. Prefers an executable match, because an
# archive can legitimately carry a same-named non-executable file beside it.
prebuilt_binary() { # prebuilt_binary <binary> <asset-name-for-errors>
  local b="$1" asset="$2" path
  path="$(find "$TMPDIR_INSTALL" -type f -name "$b" -perm -u+x 2>/dev/null | head -n1)"
  [ -z "$path" ] && path="$(find "$TMPDIR_INSTALL" -type f -name "$b" 2>/dev/null | head -n1)"
  [ -n "$path" ] || die "$b was not found inside $asset"
  printf '%s\n' "$path"
}

# Build from a git checkout in the state dir (clones once, then pulls). If this
# script is being run from inside a checkout, build that instead of cloning.
build_from_source() { # build_from_source [tag]  -> echoes the installed version marker
  ensure_build_deps
  local tag="${1:-}" src here
  here="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"

  # `$REPO`, not `$APP`: this asks "is this OUR checkout", and the crate's package name is not
  # `$APP` — it is `agent-manager`, which is exactly the string the rename is retiring. Matching
  # the repository URL cannot drift with either name.
  if [ -n "$here" ] && [ -f "$here/Cargo.toml" ] && grep -q "$REPO" "$here/Cargo.toml" 2>/dev/null; then
    src="$here"
    if [ -n "$tag" ]; then
      local head wanted
      head="$(git -C "$src" rev-parse HEAD 2>/dev/null || true)"
      wanted="$(git -C "$src" rev-parse "${tag}^{commit}" 2>/dev/null || true)"
      [ -n "$wanted" ] || die "could not resolve requested version $tag in the local checkout"
      [ "$head" = "$wanted" ] \
        || die "requested $tag does not match the local checkout HEAD; run the installer outside the checkout"
    fi
    info "Building from the local checkout at ${src}…" >&2
  else
    src="$STATE_DIR/source"
    if [ -d "$src/.git" ]; then
      info "Updating source checkout at ${src}…" >&2
      git -C "$src" fetch --quiet --tags origin || warn "git fetch failed; building the checkout as-is"
    else
      info "Cloning $REPO into ${src}…" >&2
      mkdir -p "$STATE_DIR"
      git clone --quiet "https://github.com/$REPO.git" "$src" || die "git clone failed"
    fi
    if [ -n "$tag" ]; then
      git -C "$src" checkout --quiet "$tag" || die "could not check out $tag"
    else
      git -C "$src" checkout --quiet origin/HEAD 2>/dev/null \
        || git -C "$src" pull --quiet --ff-only 2>/dev/null || true
    fi
  fi

  info "Compiling (cargo build --release --locked)… this can take a few minutes." >&2
  ( cd "$src" && cargo build --release --locked ) || die "cargo build failed"
  mkdir -p "$LIBEXEC_DIR"
  local b
  for b in $BINS; do
    [ -f "$src/target/release/$b" ] || die "$b was not produced by the build"
    install_binary "$src/target/release/$b" "$LIBEXEC_DIR/$b"
  done
  drop_displaced_backups

  local sha
  sha="$(git -C "$src" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  printf '%s\n' "source@$sha"
}

# Write the launcher wrappers (bin/pmd, bin/pmtui) that self-update on open.
write_wrappers() {
  mkdir -p "$BIN_DIR"
  local b w
  for b in $BINS; do
    w="$BIN_DIR/$b"
    local staged="$w.new.$$"
    cat > "$staged" <<EOF
#!/usr/bin/env bash
# pmtui launcher for '$b' — throttled, non-blocking auto-update on open.
# Opt out entirely with: PMTUI_NO_UPDATE=1 (AGENT_MANAGER_NO_UPDATE=1 still works)
SELF="$b"
LIBEXEC="$LIBEXEC_DIR"
STATE="$STATE_DIR"
CACHE="$CACHE_DIR"
REAL="\$LIBEXEC/\$SELF"

if [ -z "\${PMTUI_NO_UPDATE:-\${AGENT_MANAGER_NO_UPDATE:-}}" ] && [ -f "\$STATE/install.sh" ]; then
  stamp="\$CACHE/last-update-check"
  now="\$(date +%s 2>/dev/null || echo 0)"
  last=0; [ -f "\$stamp" ] && last="\$(cat "\$stamp" 2>/dev/null || echo 0)"
  if [ "\$now" -ge "\$((last + 86400))" ] 2>/dev/null; then
    mkdir -p "\$CACHE" 2>/dev/null || true
    lock="\$CACHE/update.lock"
    if [ -d "\$lock" ]; then
      owner="\$(cat "\$lock/pid" 2>/dev/null || true)"
      lock_mtime="\$(stat -c %Y "\$lock" 2>/dev/null \\
        || stat -f %m "\$lock" 2>/dev/null || echo "\$now")"
      if { [ -n "\$owner" ] && ! kill -0 "\$owner" 2>/dev/null; } \\
          || [ "\$now" -ge "\$((lock_mtime + 86400))" ] 2>/dev/null; then
        stale="\$lock.stale.\$\$"
        if mv "\$lock" "\$stale" 2>/dev/null; then
          rm -rf "\$stale"
        fi
      fi
    fi
    if mkdir "\$lock" 2>/dev/null; then
      # Non-blocking and single-flight. Record success only after the update
      # completes, so a network/build failure is retried on the next launch.
      (
        owner="\${BASHPID:-\$\$}"
        printf '%s\n' "\$owner" > "\$lock/pid" 2>/dev/null || true
        cleanup_update_lock() {
          if [ "\$(cat "\$lock/pid" 2>/dev/null || true)" = "\$owner" ]; then
            rm -f "\$lock/pid" 2>/dev/null || true
            rmdir "\$lock" 2>/dev/null || true
          fi
        }
        trap cleanup_update_lock EXIT
        if bash "\$STATE/install.sh" --update --if-newer --quiet --non-interactive \\
            >>"\$STATE/update.log" 2>&1 </dev/null; then
          printf '%s\n' "\$now" > "\$stamp.new.\$\$" 2>/dev/null \\
            && mv -f "\$stamp.new.\$\$" "\$stamp" 2>/dev/null
        fi
      ) >/dev/null 2>&1 &
    fi
  fi
fi

exec "\$REAL" "\$@"
EOF
    chmod +x "$staged" && mv -f "$staged" "$w" \
      || { rm -f "$staged" 2>/dev/null; die "failed to install wrapper $w"; }
  done
}

# Carry a pre-rename install's version marker into the new state directory.
#
# COPY, NEVER MOVE, and never touch the legacy cache. A legacy launcher may be mid-update right
# now, holding `$LEGACY_CACHE_DIR/update.lock` and about to write `$LEGACY_STATE_DIR/install.sh`;
# moving those directories out from under it is how a half-finished update becomes an install with
# no script. Copying costs two small files and cannot lose anything.
#
# WHY IT RUNS AT ALL: `--check` and `--update --if-newer` read `$STATE_DIR/version` to learn what
# is installed, so a fresh new-path state directory reads as "not installed by this installer" on
# a machine that very much is. That answer is wrong on the dashboard's Updates row and it makes
# `--if-newer` reinstall the version already running.
#
# Idempotent and FAIL-OPEN: an existing new-path marker is never overwritten, and a failed copy
# leaves the old install working.
adopt_legacy_state() {
  [ -f "$STATE_DIR/version" ] && return 0
  [ -f "$LEGACY_STATE_DIR/version" ] || return 0
  mkdir -p "$STATE_DIR" 2>/dev/null || return 0
  local f
  for f in version install-manifest; do
    [ -f "$LEGACY_STATE_DIR/$f" ] || continue
    cp -f "$LEGACY_STATE_DIR/$f" "$STATE_DIR/$f" 2>/dev/null || true
  done
  return 0
}

# Record what we installed so --uninstall can remove exactly that.
write_manifest() { # write_manifest <version-marker>
  mkdir -p "$STATE_DIR"
  printf '%s\n' "$1" > "$STATE_DIR/version"
  {
    local b
    for b in $BINS; do
      printf '%s\n' "$LIBEXEC_DIR/$b"
      printf '%s\n' "$BIN_DIR/$b"
    done
  } > "$STATE_DIR/install-manifest"
  # Keep a copy of ourselves so the wrappers (and `--update`) work after the
  # original `curl | bash` pipe is gone.
  if [ -f "${BASH_SOURCE[0]:-}" ] && [ "${BASH_SOURCE[0]:-}" != "$STATE_DIR/install.sh" ]; then
    cp -f "${BASH_SOURCE[0]}" "$STATE_DIR/install.sh" 2>/dev/null || true
  fi
  if [ ! -f "$STATE_DIR/install.sh" ]; then
    # Running via `curl | bash` (no file on disk): fetch a copy for the wrappers.
    download "https://raw.githubusercontent.com/$REPO/main/install.sh" "$STATE_DIR/install.sh" 2>/dev/null || true
  fi
  chmod +x "$STATE_DIR/install.sh" 2>/dev/null || true
}

path_advice() {
  case ":$PATH:" in
    *":$BIN_DIR:"*) return 0 ;;
  esac
  warn "$BIN_DIR is not on your PATH."
  local rc="your shell profile"
  case "${SHELL:-}" in
    */zsh)  rc="~/.zshrc" ;;
    */bash) rc="~/.bashrc" ;;
  esac
  printf '%s\n' "  Add this line to ${C_BLD}$rc${C_RST} and restart your shell:" >&2
  printf '%s\n' "    ${C_BLD}export PATH=\"$BIN_DIR:\$PATH\"${C_RST}" >&2
}

# Name any process still running the build this install REPLACED.
#
# The install is deliberately ETXTBSY-safe — it renames over the path, so a running process keeps
# its old inode (see install_binary). That safety is also the problem: a role holder keeps its code
# for its process life, so an upgraded machine can still have a pre-upgrade broker holding the
# spawn-broker lease. Measured on a live fleet: a `pmtui broker --drain` started at 16:59:59 against
# a binary replaced at 19:09:59 failed five consecutive scheduled firings, because it was parsing a
# new schedules file with old structs.
#
# IT NAMES THEM AND STOPS. Killing a broker from here is NOT safe: a claim precedes every side
# effect, so an exit between a claim and its launch loses that run, and an installer cannot know it
# is between frames — which is why the broker only ever yields after the refresh that finishes a
# harvest. So this reports, and the person decides.
#
# `pgrep -f` is the only portable-enough probe: `-f` matches the full command line on both Linux and
# macOS. A machine without `pgrep` simply gets no note, which is the same as today.
report_stale_holders() {
  command -v pgrep >/dev/null 2>&1 || return 0
  local pids pid started
  pids="$(pgrep -f 'pmtui (broker|--daemon)|pmd --socket' 2>/dev/null || true)"
  [ -n "$pids" ] || return 0
  for pid in $pids; do
    # Elapsed time, not a start clock: `ps -o etime` is in POSIX and needs no date arithmetic.
    started="$(ps -o etime= -p "$pid" 2>/dev/null | tr -d ' ' || true)"
    [ -n "$started" ] || continue
    case "$started" in
      # Anything with an hours or days field has outlived a normal drain by a wide margin.
      *-*|*:*:*)
        warn "pid $pid has been running for $started and still has the build this install replaced."
        printf '%s\n' "  A draining broker from this build onwards picks up a new build itself, at" >&2
        printf '%s\n' "  a frame boundary. One started BEFORE this install cannot: it keeps its code" >&2
        printf '%s\n' "  for its process life, so this needs a MANUAL handover, not a refresh." >&2
        printf '%s\n' "  Restart it when nothing is mid-launch:" >&2
        printf '%s\n' "    ${C_BLD}kill $pid${C_RST}   # its supervisor starts a fresh one" >&2
        ;;
    esac
  done
}

verify_install() {
  local pmd="$BIN_DIR/pmd"
  [ -x "$pmd" ] || pmd="$LIBEXEC_DIR/pmd"
  if [ -x "$pmd" ] && "$pmd" --help >/dev/null 2>&1; then
    ok "pmd and pmtui are installed."
  else
    warn "installed the files but 'pmd --help' did not run cleanly — check $LIBEXEC_DIR"
  fi
  report_stale_holders
}

# install_skills <tag or empty>: install the published skills for Claude Code and Codex, pinned to
# the release just installed (empty = main). Never fails the install: without npx, on an npx error,
# or after SKILLS_TIMEOUT seconds, it prints the command to run instead. npx is idempotent, so every
# install and update runs it, including one that finds the binaries current.
SKILLS="pmtui-worker pmtui-spawn pmtui-message pmtui-schedule pmtui-coordinator"
SKILLS_TIMEOUT="${AGENT_MANAGER_SKILLS_TIMEOUT:-120}"
install_skills() {
  local cmd pid watchdog rc=1 timeout="$SKILLS_TIMEOUT"
  # Only a positive integer: `sleep` of anything else returns at once and kills npx.
  case "$timeout" in '' | *[!0-9]* | 0*) timeout=120 ;; esac
  # `#<ref>` is a git ref in every skills CLI that takes one; `@<ref>` is a skill filter before 1.8.
  set -- skills add "$REPO${1:+#$1}" -g -y -a claude-code -a codex
  cmd="npx $*"
  if have npx; then
    info "Installing the pmtui skills with npx (up to ${timeout}s)…"
    DISABLE_TELEMETRY=1 npx -y "$@" </dev/null >/dev/null 2>&1 &
    pid=$!
    # A hung npx must not hold the update lock: the background update waits on this call.
    ( sleep "$timeout"; pkill -P "$pid"; kill "$pid" ) >/dev/null 2>&1 &
    watchdog=$!
    if wait "$pid"; then rc=0; else rc=$?; fi
    kill "$watchdog" 2>/dev/null || true
  fi
  if [ "$rc" -eq 0 ]; then
    ok "Installed the pmtui skills for Claude Code and Codex."
  else
    warn "the pmtui skills are not installed; run: $cmd"
  fi
}

do_install() {
  banner
  detect_platform
  ensure_tmux

  local marker="" tag=""
  if [ "$FROM_SOURCE" -eq 1 ]; then
    marker="$(build_from_source "$REQ_VERSION")"
  else
    tag="$REQ_VERSION"
    if [ -z "$tag" ]; then
      # Name the real reason for a source build. "No published releases found" was printed for a
      # rate-limited API too, which sent users to a multi-minute compile — or to a dead end if they
      # had no Rust toolchain — while a working binary sat published.
      set +e
      tag="$(latest_tag)"
      local latest_rc=$?
      set -e
      case "$latest_rc" in
        0) ;;
        10) info "No published releases found." ;;
        *) warn "could not reach GitHub to find the latest release (rate limit, proxy or network)" ;;
      esac
    fi
    if [ -n "$tag" ]; then
      if marker="$(install_prebuilt "$tag")"; then
        :
      else
        local prebuilt_rc=$?
        [ "$prebuilt_rc" -eq 10 ] || exit "$prebuilt_rc"
        marker=""
      fi
    fi
    # No `else` here: the reason there is no tag was already named above, by outcome. A second
    # blanket "No published releases found" is how the wrong cause got printed in the first place.
    if [ -z "$marker" ]; then
      info "Falling back to building from source."
      marker="$(build_from_source "$REQ_VERSION")"
    fi
  fi

  # A failed install_binary die()s inside the command substitution above, so an empty
  # marker means nothing landed — never record that as a successful install.
  [ -n "$marker" ] || die "installation failed — no binaries were installed"

  if [ "$NO_WRAPPER" -eq 1 ]; then
    mkdir -p "$BIN_DIR"
    local b
    for b in $BINS; do
      install_binary "$LIBEXEC_DIR/$b" "$BIN_DIR/$b"
    done
  else
    write_wrappers
  fi
  write_manifest "$marker"

  ok "Installed ${C_BLD}$marker${C_RST} → $BIN_DIR/{pmd,pmtui}"
  [ "$NO_WRAPPER" -eq 1 ] || info "Auto-update-on-open is on (opt out with PMTUI_NO_UPDATE=1)."
  path_advice
  verify_install
  case "$marker" in
    source@*) install_skills "" ;;
    *) install_skills "$marker" ;;
  esac
  [ "$QUIET" -eq 1 ] || cat <<EOF

${C_BLD}Get started:${C_RST}
  pmtui                                          # open the dashboard
  pmd --registry ./registry.json --socket pmd    # run the daemon
  pmtui --help / pmd --help                      # options

Uninstall any time:  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- --uninstall
EOF
}

# Report what is installed and what is newest, and change NOTHING.
#
# This exists for the dashboard's Settings row, which wants the answer without the side effect:
# `--update --if-newer` also decides, downloads and replaces, and a human asking "is there an
# update?" has not asked for any of that.
#
# Always prints the same TWO lines, so one parser handles every outcome:
#   current=<marker or empty>    # $STATE_DIR/version; empty = not installed by this installer
#   latest=<tag or empty>
#
# and EXITS WITH `latest_tag`'s verdict — 0 found, 10 GitHub answered and nothing is published,
# 1 GitHub could not be asked. Collapsing those into "no update" is the lie that matters here: it
# would tell someone they are up to date when the truth is that the network was unreachable.
do_check() {
  local cur="" remote="" rc=0
  [ -f "$STATE_DIR/version" ] && cur="$(cat "$STATE_DIR/version" 2>/dev/null || echo "")"
  # `if` rather than a bare assignment: this script runs under `set -e`, where a non-zero
  # `latest_tag` would abort before the two lines are printed — and a caller that gets no output
  # cannot tell "unreachable" from "crashed".
  if remote="$(latest_tag)"; then rc=0; else rc=$?; fi
  printf 'current=%s\n' "$cur"
  printf 'latest=%s\n' "$remote"
  return "$rc"
}

do_update() {
  detect_platform
  local cur=""
  [ -f "$STATE_DIR/version" ] && cur="$(cat "$STATE_DIR/version" 2>/dev/null || echo "")"

  # WHICH REF TO TAKE OUR OWN NEXT COPY FROM, resolved before anything else because the refresh has
  # to happen before the `--if-newer` arms below RETURN. A RELEASE, not `main`: refreshing from the
  # branch put unreleased installer code on every machine that ran an update, so a mistake merged to
  # `main` shipped to users before any release said it was ready — and this script is the authority
  # on versions. Resolved ONCE and reused by the `--if-newer` comparison, so the common path makes
  # no extra request. An unreachable or empty answer leaves it blank and `refresh_self` falls back
  # to `main`, which is still better than not refreshing at all. A SOURCE install deliberately skips
  # the lookup: it tracks a branch, so the branch is the right ref for it too.
  local remote=""
  case "$cur" in
    source@*) : ;;
    *)
      if [ -n "$REQ_VERSION" ]; then
        remote="$REQ_VERSION"
      # `if` rather than a bare assignment, as in `do_check`: a non-zero `latest_tag` under `set -e`
      # would abort the update instead of falling back.
      elif remote="$(latest_tag)"; then :; else remote=""; fi
      ;;
  esac

  # FIRST, and unconditionally: the `--if-newer` arms below RETURN, so anything after them is never
  # reached on the common path — which is exactly where a machine with current binaries and a stale
  # script would be stuck forever, told "Already up to date" by a script too old to be asked
  # anything.
  refresh_self ${remote:+"$remote"}

  if [ "$IF_NEWER" -eq 1 ]; then
    case "$cur" in
      source@*)
        # Source install: "newer" means the tracked branch moved.
        local src="$STATE_DIR/source"
        if [ -d "$src/.git" ]; then
          git -C "$src" fetch --quiet origin 2>/dev/null || true
          local head up
          head="$(git -C "$src" rev-parse HEAD 2>/dev/null || echo x)"
          up="$(git -C "$src" rev-parse '@{u}' 2>/dev/null || git -C "$src" rev-parse origin/HEAD 2>/dev/null || echo y)"
          [ "$head" = "$up" ] && { info "Already up to date."; install_skills ""; return 0; }
        fi
        FROM_SOURCE=1
        ;;
      *)
        [ -n "$remote" ] && [ "$remote" = "$cur" ] && {
          info "Already up to date ($cur)."
          install_skills "$cur"
          return 0
        }
        ;;
    esac
  fi

  info "Updating (current: ${cur:-none})…"
  do_install
}

do_uninstall() {
  banner
  info "This removes the pmd/pmtui commands and pmtui's own files."
  info "Your registry (~/.config/pmd) and each project's on-disk state are left untouched."
  if ! confirm "Uninstall pmtui?"; then
    info "Cancelled."; return 0
  fi
  if [ -f "$STATE_DIR/install-manifest" ]; then
    local f
    while IFS= read -r f; do
      [ -n "$f" ] && rm -f "$f" 2>/dev/null && info "removed $f"
    done < "$STATE_DIR/install-manifest"
  else
    # No manifest — remove the well-known paths.
    local b
    for b in $BINS; do rm -f "$BIN_DIR/$b" "$LIBEXEC_DIR/$b" 2>/dev/null; done
  fi
  # STATE_DIR/CACHE_DIR always end in /$APP, so they are safe to remove outright.
  # LIBEXEC_DIR may be an env override pointing at a shared dir (AGENT_MANAGER_LIBEXEC
  # is used verbatim), so only remove it if our binaries left it empty — never rm -rf
  # a directory we don't own.
  # BOTH ROOTS, because an install that predates the rename left the legacy ones and an uninstall
  # that leaves them behind is the one case where "uninstalled" is a false statement: the legacy
  # launcher's own copy of this script is in there, still able to reinstall on the next open.
  rm -rf "$STATE_DIR" "$CACHE_DIR" "$LEGACY_STATE_DIR" "$LEGACY_CACHE_DIR" 2>/dev/null || true
  rmdir "$LIBEXEC_DIR" "$LEGACY_LIBEXEC_DIR" 2>/dev/null || true
  ok "pmtui uninstalled."
  info "The pmtui skills stay installed; remove them with: npx skills remove -g -y $SKILLS"
}

main() {
  parse_args "$@"
  adopt_legacy_state
  case "$ACTION" in
    install)   do_install ;;
    update)    do_update ;;
    check)     do_check ;;
    uninstall) do_uninstall ;;
    *) die "internal: unknown action $ACTION" ;;
  esac
}

# Allow tests/review to `source` this file without executing it.
if [ -z "${AGENT_MANAGER_INSTALL_SH_SOURCE_ONLY:-}" ]; then
  main "$@"
fi
