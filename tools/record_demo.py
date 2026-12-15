"""Automated recorder for the EVERWORLD: PRISON demo.

Records each demo segment inside a dedicated Xvfb display with ffmpeg,
then assembles and exports a FilmCraft project through filmcraft-cli.
"""

from __future__ import annotations

import contextlib
import os
import re
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Scene:
    index: int
    time: str
    title: str
    beats: tuple[str, ...]
    playable: bool


_STRING = r'"((?:[^"\\]|\\.)*)"'


def _unescape(text: str) -> str:
    return text.replace('\\"', '"').replace("\\\\", "\\")


def parse_scenes(path: Path) -> list[Scene]:
    source = Path(path).read_text(encoding="utf-8")
    blocks = re.findall(r"SceneInfo\s*\{(.*?)\n\s*\},", source, flags=re.S)
    if not blocks:
        raise ValueError(f"{path}: no SceneInfo entries found")
    scenes: list[Scene] = []
    for index, block in enumerate(blocks):
        time_m = re.search(rf"time:\s*{_STRING}", block)
        title_m = re.search(rf"title:\s*{_STRING}", block)
        beats_m = re.search(r"beats:\s*&\[(.*?)\]", block, flags=re.S)
        playable_m = re.search(r"playable:\s*(true|false)", block)
        if not (time_m and title_m and beats_m and playable_m):
            raise ValueError(f"{path}: malformed SceneInfo entry #{index}")
        beats = tuple(_unescape(b) for b in re.findall(_STRING, beats_m.group(1)))
        scenes.append(
            Scene(
                index=index,
                time=_unescape(time_m.group(1)),
                title=_unescape(title_m.group(1)),
                beats=beats,
                playable=playable_m.group(1) == "true",
            )
        )
    return scenes


def allocate_card_seconds(target_seconds: float, fixed_seconds: float, card_count: int) -> float:
    if card_count <= 0:
        raise ValueError("card_count must be greater than zero")
    remaining = target_seconds - fixed_seconds
    if remaining <= 0:
        raise ValueError(
            f"target {target_seconds:.2f}s leaves no time for cards after fixed {fixed_seconds:.2f}s"
        )
    return remaining / card_count


@dataclass
class CaptureConfig:
    width: int = 1920
    height: int = 1080
    fps: int = 30
    timescale: float = 1.0
    audio_device: str | None = None


def pick_display(existing: set[str] | None = None) -> str:
    if existing is None:
        existing = {
            f":{p.name[1:]}"
            for p in Path("/tmp/.X11-unix").glob("X*")
            if p.name[1:].isdigit()
        }
    for number in range(90, 121):
        display = f":{number}"
        if display not in existing:
            return display
    raise RuntimeError("no free X display between :90 and :120")


@contextlib.contextmanager
def temporary_settings(
    repo_root: Path, width: int, height: int, audio_device: str = "none"
):
    path = Path(repo_root) / "settings.cfg"
    original = path.read_bytes() if path.exists() else None
    text = (
        "# Temporary settings written by tools/record_demo.py\n"
        f"render_width = {width}\n"
        f"render_height = {height}\n"
        "vsync = off\n"
        "gpu_validation = off\n"
        f"audio_device = {audio_device}\n"
        "master_volume = 1.0\n"
    )
    path.write_text(text, encoding="utf-8")
    try:
        yield
    finally:
        if original is None:
            path.unlink(missing_ok=True)
        else:
            path.write_bytes(original)


def game_env(
    scene: int | None, auto: bool, trace: bool, timescale: float
) -> dict[str, str]:
    env = dict(os.environ)
    for key in ("PRISON_SCENE", "PRISON_AUTO", "PRISON_TRACE", "PRISON_TIMESCALE", "PRISON_CAM"):
        env.pop(key, None)
    if scene is not None:
        env["PRISON_SCENE"] = str(scene)
    if auto:
        env["PRISON_AUTO"] = "1"
    if trace:
        env["PRISON_TRACE"] = "1"
    if timescale != 1.0:
        env["PRISON_TIMESCALE"] = str(timescale)
    return env


def ffmpeg_capture_cmd(
    display: str,
    output: Path,
    cfg: CaptureConfig,
    duration: float | None = None,
) -> list[str]:
    cmd = [
        "ffmpeg",
        "-y",
        "-loglevel",
        "warning",
        "-f",
        "x11grab",
        "-draw_mouse",
        "0",
        "-framerate",
        str(cfg.fps),
        "-video_size",
        f"{cfg.width}x{cfg.height}",
        "-i",
        f"{display}.0",
    ]
    if cfg.audio_device:
        cmd += ["-f", "pulse", "-i", cfg.audio_device, "-c:a", "aac", "-b:a", "192k"]
    cmd += [
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
    ]
    if duration is not None:
        cmd += ["-t", f"{duration:g}"]
    cmd.append(str(output))
    return cmd


def wait_for_log_marker(
    log_path: Path,
    marker: str,
    process: subprocess.Popen[str],
    timeout: float,
) -> None:
    log_path = Path(log_path)
    deadline = time.monotonic() + timeout
    while True:
        try:
            text = log_path.read_text(encoding="utf-8", errors="replace")
        except FileNotFoundError:
            text = ""
        if marker in text:
            return
        if process.poll() is not None:
            raise RuntimeError(
                f"game exited with code {process.returncode} before marker {marker!r}; log: {log_path}"
            )
        if time.monotonic() >= deadline:
            raise RuntimeError(
                f"timeout after {timeout:.1f}s waiting for {marker!r}; log: {log_path}"
            )
        time.sleep(0.1)
