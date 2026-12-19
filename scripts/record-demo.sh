#!/usr/bin/env bash
# Re-record docs/demo.gif from real pmtui frames (scratch state, private tmux sockets): scripts/record-demo.sh [out.gif]
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
GIF=${1:-$ROOT/docs/demo.gif}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

cd "$ROOT"
PMTUI_DEMO_OUT="$WORK" cargo test --test integration ui_gallery::readme_demo_keyframes -- \
  --ignored --exact --test-threads=1 >"$WORK/test.log" 2>&1 || { cat "$WORK/test.log" >&2; exit 1; }
[[ -s $WORK/frames.txt ]] || { echo "no keyframes written" >&2; exit 1; }

: >"$WORK/concat.txt"
while read -r ansi hold; do
  png="$WORK/${ansi%.ansi}.png"
  python3 scripts/ansi-frame-to-png.py "$WORK/$ansi" "$png" >/dev/null
  printf "file '%s'\nduration %s\n" "$png" "$hold" >>"$WORK/concat.txt"
done <"$WORK/frames.txt"
# The concat demuxer drops the last duration unless the last file is listed again.
printf "file '%s'\n" "$png" >>"$WORK/concat.txt"

ffmpeg -loglevel error -y -f concat -safe 0 -i "$WORK/concat.txt" \
  -vf "fps=10,scale=1200:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=full:max_colors=128[p];[b][p]paletteuse=dither=none" \
  -loop 0 "$GIF"
echo "wrote $GIF ($(du -h "$GIF" | cut -f1))"
