#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${PM_INSTALL_DIR:-${HOME:?HOME is required}/.local/bin}"
BUILD=1
REPLACE_INSTALLED=0

usage() {
  cat <<'EOF'
Usage: scripts/link-release.sh [--no-build] [--dir PATH] [--replace-installed]

Build pmd and pmtui in release mode, then symlink them into PATH.

  --no-build            Link existing release binaries without compiling
  --dir PATH            Link directory (default: PM_INSTALL_DIR or ~/.local/bin)
  --replace-installed   Overwrite an install.sh release in place, so the launchers on
                        PATH run this working copy. Keeps the displaced release as
                        <name>.release, and --restore-installed puts it back.
  --restore-installed   Put the displaced release back and build nothing
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --no-build)
      BUILD=0
      ;;
    --replace-installed)
      REPLACE_INSTALLED=1
      ;;
    --restore-installed)
      REPLACE_INSTALLED=restore
      BUILD=0
      ;;
    --dir)
      [ "$#" -ge 2 ] || { echo "--dir requires a path" >&2; exit 2; }
      BIN_DIR="$2"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

case "$BIN_DIR" in
  /*) ;;
  *) BIN_DIR="$PWD/$BIN_DIR" ;;
esac
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
case "$TARGET_DIR" in
  /*) ;;
  *) TARGET_DIR="$ROOT/$TARGET_DIR" ;;
esac
RELEASE_DIR="${PM_RELEASE_DIR:-$TARGET_DIR/release}"
case "$RELEASE_DIR" in
  /*) ;;
  *) RELEASE_DIR="$PWD/$RELEASE_DIR" ;;
esac

# WHERE AN install.sh RELEASE KEEPS ITS BINARIES. `$BIN_DIR/pmtui` is then a launcher script that
# auto-updates and execs `$LIBEXEC/pmtui`, so replacing the launcher would throw the updater away.
# Echo the wrapper's own `LIBEXEC=` rather than guessing the path.
installed_libexec() {
  local launcher="$1"
  [ -f "$launcher" ] && [ ! -L "$launcher" ] || return 1
  sed -n 's/^LIBEXEC="\(.*\)"$/\1/p' "$launcher" | head -1 | grep . || return 1
}

if [ "$REPLACE_INSTALLED" = restore ]; then
  restored=0
  for name in pmd pmtui; do
    libexec="$(installed_libexec "$BIN_DIR/$name" || true)"
    [ -n "$libexec" ] && [ -f "$libexec/$name.release" ] || continue
    mv -f "$libexec/$name.release" "$libexec/$name"
    printf 'restored the installed release: %s\n' "$libexec/$name"
    restored=1
  done
  [ "$restored" -eq 1 ] || echo 'nothing to restore: no <name>.release beside an installed launcher' >&2
  exit 0
fi

if [ "$BUILD" -eq 1 ]; then
  (
    cd "$ROOT"
    CARGO_TARGET_DIR="$TARGET_DIR" \
      "${CARGO:-cargo}" build --release --locked --bin pmd --bin pmtui
  )
fi

mkdir -p "$BIN_DIR"
for name in pmd pmtui; do
  target="$RELEASE_DIR/$name"
  link="$BIN_DIR/$name"
  { [ -f "$target" ] && [ -x "$target" ]; } || {
    echo "release binary is missing or not executable: $target" >&2
    exit 1
  }
  if [ -e "$link" ] && [ ! -L "$link" ]; then
    if [ "$REPLACE_INSTALLED" -eq 1 ] && installed_libexec "$link" >/dev/null; then
      continue
    fi
    echo "refusing to replace non-symlink: $link" >&2
    if installed_libexec "$link" >/dev/null 2>&1; then
      echo "  it is an install.sh launcher; pass --replace-installed to put this build behind it" >&2
    fi
    exit 1
  fi
done

for name in pmd pmtui; do
  target="$RELEASE_DIR/$name"
  link="$BIN_DIR/$name"
  libexec=""
  [ "$REPLACE_INSTALLED" -eq 1 ] && libexec="$(installed_libexec "$link" || true)"
  if [ -n "$libexec" ]; then
    # KEEP THE FIRST DISPLACED RELEASE AND NEVER OVERWRITE IT, so a second run does not make the
    # backup a copy of a working-copy build and strand the real release.
    [ -e "$libexec/$name.release" ] || cp -p "$libexec/$name" "$libexec/$name.release"
    # Not `cp` over a running image: a live pmd or pmtui holds that inode, and writing into it
    # corrupts the running process. `install` replaces the directory entry instead.
    install -m 755 "$target" "$libexec/$name.new.$$"
    mv -f "$libexec/$name.new.$$" "$libexec/$name"
    printf 'replaced the installed %s with this build (release kept at %s)\n' \
      "$name" "$libexec/$name.release"
  else
    ln -sfn "$target" "$link"
    printf 'linked %s -> %s\n' "$link" "$target"
  fi
done

if [ "$REPLACE_INSTALLED" -eq 1 ]; then
  cat <<'EOF'
The launchers auto-update once a day and would pull the released build back over this one.
Export AGENT_MANAGER_NO_UPDATE=1 while you test, and run
scripts/link-release.sh --restore-installed when you are done.
EOF
fi

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) printf 'add %s to PATH to use pmd and pmtui\n' "$BIN_DIR" ;;
esac
