#!/usr/bin/env bash
# Video mode: plays the demo by itself and writes one MP4 per scene for
# editing (src/video.rs). Offline: every frame is 1/FPS of game time, so
# slow rendering only makes the recording take longer.
#
#   tools/record_video.sh [out_dir]            # all scenes, 960x540, 30 fps
#   SIZE=1920x1080 FPS=60 CRF=18 tools/record_video.sh out/hq
#   SCENES=3-4 tools/record_video.sh out/laundry
#   HUD=0 tools/record_video.sh out/clean       # no HUD or subtitles
#
# Builds with the `video` feature into target/video (the normal binary and
# shipped builds don't contain video mode). Runs in its own virtual X
# server at SIZE, which is the output size; the 3D resolution and shadow
# quality are in <out_dir>/video.cfg (written on the first run).
set -euo pipefail
cd "$(dirname "$0")/.."

OUT=${1:-out/video/$(date +%Y%m%d-%H%M%S)}
SIZE=${SIZE:-960x540}
FPS=${FPS:-30}
CRF=${CRF:-23}
SCENES=${SCENES:-1-7}
HUD=${HUD:-1}
DISPLAY_NUM=${DISPLAY_NUM:-93}

cargo build --release --features video --target-dir target/video
mkdir -p "$OUT"
OUT=$(realpath "$OUT")

Xvfb ":$DISPLAY_NUM" -screen 0 "${SIZE}x24" -nolisten tcp >/dev/null 2>&1 &
XVFB=$!
trap 'kill $XVFB 2>/dev/null || true' EXIT
sleep 1

echo "recording scenes $SCENES at $SIZE, $FPS fps -> $OUT (log: $OUT/game.log)"
start=$(date +%s)
DISPLAY=":$DISPLAY_NUM" PRISON_VIDEO="$OUT" PRISON_VIDEO_FPS="$FPS" PRISON_VIDEO_CRF="$CRF" \
    PRISON_VIDEO_SCENES="$SCENES" PRISON_VIDEO_HUD="$HUD" \
    ./target/video/release/prison 2>&1 | tee "$OUT/game.log" | grep --line-buffered -E "video:|scene →|ERROR|panicked" || true
echo "done in $(( $(date +%s) - start )) s:"
if [ -f "$OUT/voice_cues.tsv" ] && [ "${VOICE:-1}" != "0" ]; then
    python3 tools/mux_voice.py "$OUT" --replace
fi
ls -la "$OUT"/*.mp4 2>/dev/null || echo "no video written; see $OUT/game.log"
