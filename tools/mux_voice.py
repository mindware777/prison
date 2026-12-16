#!/usr/bin/env python3
"""Mix in-game voice cues into scene videos recorded by tools/record_video.sh.

The game records `voice_cues.tsv` (scene, start time, language key) whenever
a spoken line starts during video mode. This script builds the matching
audio track from `assets/voice/en/<key>.wav` and muxes it onto each
`scene_XX.mp4`. With --replace the original scene file is replaced.
"""
import argparse
import subprocess
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VOICES = ROOT / "assets" / "voice" / "en"


def probe_duration(path: Path) -> float:
    proc = subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"ffprobe {path}: {proc.stderr.strip()}")
    return float(proc.stdout.strip())


def wav_duration(path: Path) -> float:
    with wave.open(str(path)) as w:
        return w.getnframes() / w.getframerate()


def read_cues(path: Path) -> dict[int, list[tuple[float, str]]]:
    cues: dict[int, list[tuple[float, str]]] = {}
    if not path.exists():
        return cues
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        scene, time, key = parts
        cues.setdefault(int(scene), []).append((float(time), key.strip()))
    return cues


def mux_scene(video: Path, cues: list[tuple[float, str]], replace: bool) -> Path:
    duration = probe_duration(video)
    inputs = ["-i", str(video)]
    parts = [f"anullsrc=r=48000:cl=mono,atrim=duration={duration:.3f}[a0]"]
    labels = ["[a0]"]
    used = 0
    for time, key in sorted(cues):
        wav = VOICES / f"{key}.wav"
        if not wav.is_file():
            print(f"warning: missing voice clip for {key}: {wav}", file=sys.stderr)
            continue
        used += 1
        inputs += ["-i", str(wav)]
        delay_ms = max(0, int(round(time * 1000)))
        parts.append(f"[{used}:a]aresample=48000,adelay={delay_ms}:all=1[a{used}]")
        labels.append(f"[a{used}]")
    if used == 0:
        return video
    parts.append(f"{''.join(labels)}amix=inputs={len(labels)}:normalize=0:duration=first[aout]")
    target = video.with_name(f"{video.stem}_voiced.mp4") if not replace else video.with_name(f".{video.name}.tmp.mp4")
    cmd = ["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(parts),
           "-map", "0:v:0", "-map", "[aout]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k",
           "-shortest", "-movflags", "+faststart", str(target)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"ffmpeg mux {video}: {proc.stderr.strip()}")
    if replace:
        target.replace(video)
        return video
    return target


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dir", type=Path, help="recording output directory with voice_cues.tsv")
    parser.add_argument("--replace", action="store_true", help="replace scene_XX.mp4 in place")
    args = parser.parse_args()
    out = args.dir.resolve()
    cues = read_cues(out / "voice_cues.tsv")
    if not cues:
        print(f"no voice cues in {out / 'voice_cues.tsv'}")
        return 0
    for scene, items in sorted(cues.items()):
        video = out / f"scene_{scene:02d}.mp4"
        if not video.is_file():
            print(f"warning: no video for scene {scene}: {video}", file=sys.stderr)
            continue
        result = mux_scene(video, items, args.replace)
        print(f"voiced scene {scene:02d}: {len(items)} cues -> {result}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
