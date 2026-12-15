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
from dataclasses import dataclass, replace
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


@dataclass
class Recording:
    kind: str
    scene_index: int | None
    label: str
    path: Path
    raw_seconds: float
    final_seconds: float
    speed: float
    source_in: float = 0.0


CARD_RAW_SECONDS = 5.0


def build_plan(
    scenes: list[Scene],
    target_seconds: float,
    title_seconds: float = 6.0,
    end_seconds: float = 6.0,
) -> list[Recording]:
    fixed = title_seconds + end_seconds
    if target_seconds <= fixed:
        raise ValueError(
            f"target {target_seconds:.2f}s must exceed title + end ({fixed:.2f}s)"
        )
    card_count = sum(1 for s in scenes if not s.playable)
    card_seconds = (
        allocate_card_seconds(target_seconds, fixed, card_count) if card_count else 0.0
    )
    plan: list[Recording] = [
        Recording(
            kind="title",
            scene_index=None,
            label="EVERWORLD: PRISON",
            path=Path("00-title.mp4"),
            raw_seconds=title_seconds + 0.5,
            final_seconds=title_seconds,
            speed=100.0,
        )
    ]
    for scene in scenes:
        playable = scene.playable
        plan.append(
            Recording(
                kind="scene",
                scene_index=scene.index,
                label=scene.title,
                path=Path(f"{scene.index + 1:02d}-scene-{scene.index}.mp4"),
                raw_seconds=0.0 if playable else CARD_RAW_SECONDS,
                final_seconds=0.0 if playable else card_seconds,
                speed=100.0
                if playable
                else CARD_RAW_SECONDS / card_seconds * 100.0,
            )
        )
    plan.append(
        Recording(
            kind="end",
            scene_index=None,
            label="DEMO COMPLETE",
            path=Path(f"{len(scenes) + 1:02d}-end.mp4"),
            raw_seconds=end_seconds,
            final_seconds=end_seconds,
            speed=100.0,
        )
    )
    return plan


def finalize_plan(
    plan: list[Recording], measured: dict[str, float], target_seconds: float
) -> list[Recording]:
    out = [replace(rec) for rec in plan]
    playable = [rec for rec in out if rec.kind == "scene" and rec.final_seconds == 0.0]
    for rec in playable:
        key = str(rec.path)
        if key not in measured:
            raise ValueError(f"missing measurement for playable scene {key}")
        seconds = float(measured[key])
        if seconds <= 0:
            raise ValueError(f"invalid measurement {seconds} for {key}")
        rec.raw_seconds = seconds
        rec.final_seconds = seconds
        rec.speed = 100.0
    fixed = sum(
        rec.final_seconds
        for rec in out
        if rec.kind in ("title", "end") or rec in playable
    )
    cards = [rec for rec in out if rec.kind == "scene" and rec not in playable]
    if cards:
        card_seconds = allocate_card_seconds(target_seconds, fixed, len(cards))
        for rec in cards:
            rec.raw_seconds = CARD_RAW_SECONDS
            rec.final_seconds = card_seconds
            rec.speed = CARD_RAW_SECONDS / card_seconds * 100.0
    for rec in out:
        if rec.kind in ("title", "end"):
            rec.source_in = 0.0
            rec.speed = 100.0
    return out


def probe_duration(path: Path) -> float:
    proc = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            str(path),
        ],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"ffprobe failed for {path}: {proc.stderr.strip()}")
    try:
        return float(proc.stdout.strip())
    except ValueError as exc:
        raise RuntimeError(f"ffprobe returned invalid duration for {path}: {proc.stdout!r}") from exc


def _terminate(proc: subprocess.Popen, timeout: float = 5.0) -> None:
    if proc.poll() is not None:
        return
    proc.terminate()
    try:
        proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()


def _stop_ffmpeg(proc: subprocess.Popen) -> None:
    if proc.poll() is not None:
        return
    try:
        if proc.stdin:
            proc.stdin.write(b"q\n")
            proc.stdin.flush()
    except (BrokenPipeError, OSError):
        pass
    try:
        proc.wait(timeout=15)
    except subprocess.TimeoutExpired:
        _terminate(proc)


@contextlib.contextmanager
def _xvfb(display: str, cfg: CaptureConfig, log_path: Path):
    proc = subprocess.Popen(
        [
            "Xvfb",
            display,
            "-screen",
            "0",
            f"{cfg.width}x{cfg.height}x24",
            "-nolisten",
            "tcp",
            "-ac",
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        number = display.lstrip(":")
        sock = Path(f"/tmp/.X11-unix/X{number}")
        deadline = time.monotonic() + 5.0
        while not sock.exists():
            if proc.poll() is not None:
                raise RuntimeError(f"Xvfb {display} exited with code {proc.returncode}")
            if time.monotonic() >= deadline:
                raise RuntimeError(f"Xvfb {display} did not create {sock}")
            time.sleep(0.05)
        time.sleep(0.2)
        yield proc
    finally:
        _terminate(proc)


def record_all(
    repo_root: Path,
    output_dir: Path,
    scenes: list[Scene],
    plan: list[Recording],
    cfg: CaptureConfig,
    binary: Path,
    log=print,
) -> list[Recording]:
    clips_dir = Path(output_dir) / "clips"
    clips_dir.mkdir(parents=True, exist_ok=True)
    logs_dir = Path(output_dir) / "clips"
    logs_dir.mkdir(parents=True, exist_ok=True)
    binary = Path(binary)
    if not binary.is_file():
        raise FileNotFoundError(f"game binary not found: {binary}")

    display = pick_display()
    base_env = dict(os.environ)
    base_env["DISPLAY"] = display
    recorded: list[Recording] = []

    with _xvfb(display, cfg, Path(output_dir) / "xvfb.log"):
        for rec in plan:
            clip_path = clips_dir / rec.path
            clip_path.unlink(missing_ok=True)
            game_log = clips_dir / f"{rec.path.stem}.log"
            ff_log = clips_dir / f"{rec.path.stem}.ffmpeg.log"
            game_log.write_text("", encoding="utf-8")
            ff_log.write_text("", encoding="utf-8")
            log(f"[record] {rec.label} → {clip_path.name}")

            if rec.kind == "title":
                env = game_env(None, False, False, cfg.timescale)
                mode = "title"
            elif rec.kind == "scene" and rec.scene_index is not None and scenes[rec.scene_index].playable:
                env = game_env(rec.scene_index, True, True, cfg.timescale)
                mode = "playable"
            elif rec.kind == "scene":
                env = game_env(rec.scene_index, False, False, cfg.timescale)
                mode = "card"
            else:
                env = game_env(len(scenes), False, False, cfg.timescale)
                mode = "end"
            env = {**base_env, **env}

            ffmpeg_proc: subprocess.Popen | None = None
            game_proc: subprocess.Popen | None = None
            game_out = game_log.open("w", encoding="utf-8")
            try:
                game_proc = subprocess.Popen(
                    [str(binary)],
                    cwd=str(repo_root),
                    env=env,
                    stdout=game_out,
                    stderr=subprocess.STDOUT,
                )
                if mode == "playable":
                    wait_for_log_marker(game_log, "phase=Black", game_proc, timeout=90.0)
                elif mode == "title":
                    wait_for_log_marker(game_log, "seated hips offset", game_proc, timeout=90.0)
                else:
                    wait_for_log_marker(game_log, "scene →", game_proc, timeout=90.0)
                    time.sleep(0.35)

                if mode == "title":
                    capture_seconds = rec.raw_seconds
                elif mode == "playable":
                    capture_seconds = None
                elif mode == "card":
                    capture_seconds = CARD_RAW_SECONDS
                else:
                    capture_seconds = rec.final_seconds

                ff_cmd = ffmpeg_capture_cmd(display, clip_path, cfg, duration=capture_seconds)
                with ff_log.open("w", encoding="utf-8") as ff_out:
                    ffmpeg_proc = subprocess.Popen(
                        ff_cmd,
                        stdin=subprocess.PIPE,
                        stdout=subprocess.DEVNULL,
                        stderr=ff_out,
                    )

                if mode == "playable":
                    wait_for_log_marker(game_log, "phase=Done", game_proc, timeout=600.0)
                    time.sleep(3.0)
                elif capture_seconds is not None:
                    time.sleep(capture_seconds + 0.3)

                _stop_ffmpeg(ffmpeg_proc)
                ffmpeg_proc = None
                _terminate(game_proc)
                game_proc = None
            except Exception as exc:
                if ffmpeg_proc is not None:
                    _stop_ffmpeg(ffmpeg_proc)
                if game_proc is not None:
                    _terminate(game_proc)
                raise RuntimeError(f"recording failed for {rec.label}: {exc}; log: {game_log}") from exc
            finally:
                game_out.close()

            seconds = probe_duration(clip_path)
            if seconds <= 0:
                raise RuntimeError(f"recorded empty clip {clip_path}")
            recorded.append(replace(rec, raw_seconds=seconds))
            log(f"[record]   {seconds:.2f}s")
    return recorded
