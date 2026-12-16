"""Automated recorder for the Prison demo.

Records each demo segment inside a dedicated Xvfb display with ffmpeg,
then assembles and exports a FilmCraft project through filmcraft-cli.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from dataclasses import asdict, dataclass, replace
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


def _lang_titles(path: Path) -> dict[str, str]:
    """Base-language strings (`lang/en.lang` next to `src/`), for title keys."""
    lang = Path(path).resolve().parents[2] / "lang" / "en.lang"
    out: dict[str, str] = {}
    if lang.is_file():
        for line in lang.read_text(encoding="utf-8").splitlines():
            key, sep, value = line.partition("=")
            if sep and not line.lstrip().startswith(("#", "@")):
                out[key.strip()] = value.strip()
    return out


def parse_scenes(path: Path) -> list[Scene]:
    """Scenes from the `SCENES` table. Titles may be text keys (resolved
    through `lang/en.lang`); `beats` and `playable` are optional (every
    scene is playable unless it says otherwise)."""
    source = Path(path).read_text(encoding="utf-8")
    array = re.search(r"pub\s+const\s+SCENES\b.*?=\s*&\[(.*?)\];", source, flags=re.S)
    if not array:
        raise ValueError(f"{path}: SCENES array not found")
    body = array.group(1)
    blocks = re.findall(r"SceneInfo\s*\{(.*?)\}", body, flags=re.S)
    if not blocks:
        raise ValueError(f"{path}: no SceneInfo entries found")
    if len(re.findall(r"\bSceneInfo\s*\{", body)) != len(blocks):
        raise ValueError(f"{path}: malformed SceneInfo entry")
    strings = _lang_titles(path)
    scenes: list[Scene] = []
    for index, block in enumerate(blocks):
        time_m = re.search(rf"time:\s*{_STRING}", block)
        title_m = re.search(rf"title:\s*{_STRING}", block)
        beats_m = re.search(r"beats:\s*&\[(.*?)\]", block, flags=re.S)
        playable_m = re.search(r"playable:\s*(true|false)", block)
        if not (time_m and title_m):
            raise ValueError(f"{path}: malformed SceneInfo entry #{index}")
        title = _unescape(title_m.group(1))
        beats = tuple(_unescape(b) for b in re.findall(_STRING, beats_m.group(1))) if beats_m else ()
        scenes.append(
            Scene(
                index=index,
                time=_unescape(time_m.group(1)),
                title=strings.get(title, title),
                beats=beats,
                playable=playable_m is None or playable_m.group(1) == "true",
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
    try:
        path.write_text(text, encoding="utf-8")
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
    game_seconds: float = 0.0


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
            label="Prison",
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
        target = seconds
        if rec.game_seconds > 0:
            target = min(seconds, rec.game_seconds + 3.0)
        rec.final_seconds = target
        rec.speed = seconds / target * 100.0
    fixed = sum(
        rec.final_seconds
        for rec in out
        if rec.kind in ("title", "end") or rec in playable
    )
    cards = [rec for rec in out if rec.kind == "scene" and rec not in playable]
    if cards:
        card_seconds = allocate_card_seconds(target_seconds, fixed, len(cards))
        for rec in cards:
            raw = rec.raw_seconds if rec.raw_seconds > 0 else CARD_RAW_SECONDS
            rec.raw_seconds = raw
            rec.final_seconds = card_seconds
            rec.speed = raw / card_seconds * 100.0
    else:
        if abs(fixed - target_seconds) > 1e-6:
            raise ValueError(
                f"no card scenes available to adjust timeline to target {target_seconds:.2f}s "
                f"(fixed {fixed:.2f}s)"
            )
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
            except BaseException as exc:
                if ffmpeg_proc is not None:
                    _stop_ffmpeg(ffmpeg_proc)
                if game_proc is not None:
                    _terminate(game_proc)
                if isinstance(exc, Exception):
                    raise RuntimeError(
                        f"recording failed for {rec.label}: {exc}; log: {game_log}"
                    ) from exc
                raise
            finally:
                game_out.close()

            seconds = probe_duration(clip_path)
            if seconds <= 0:
                raise RuntimeError(f"recorded empty clip {clip_path}")
            game_seconds = 0.0
            if mode == "playable":
                log_text = game_log.read_text(encoding="utf-8", errors="replace")
                ticks = [float(x) for x in re.findall(r"\bt=([0-9]+(?:\.[0-9]+)?)", log_text)]
                if ticks:
                    game_seconds = max(ticks)
            recorded.append(replace(rec, raw_seconds=seconds, game_seconds=game_seconds))
            log(f"[record]   {seconds:.2f}s" + (f" (sim {game_seconds:.1f}s)" if game_seconds else ""))
    return recorded


TICKS = 254016000000
FILMCRAFT = ["flatpak", "run", "--command=filmcraft-cli", "ai.storyteller.filmcraft"]


def check_metadata(
    meta: dict,
    expected_seconds: float,
    tolerance: float = 3.0,
    width: int = 1920,
    height: int = 1080,
    fps: float = 30.0,
    codec: str = "h264",
) -> list[str]:
    errors: list[str] = []
    duration = float(meta.get("duration", 0.0))
    if abs(duration - expected_seconds) > tolerance:
        errors.append(
            f"duration {duration:.2f}s is not within ±{tolerance:.2f}s of {expected_seconds:.2f}s"
        )
    if meta.get("width") != width or meta.get("height") != height:
        errors.append(
            f"resolution {meta.get('width')}x{meta.get('height')} != {width}x{height}"
        )
    meta_fps = float(meta.get("fps", 0.0))
    if abs(meta_fps - fps) > 0.05:
        errors.append(f"fps {meta_fps:.3f} != {fps:.3f}")
    if meta.get("codec") != codec:
        errors.append(f"codec {meta.get('codec')!r} != {codec!r}")
    return errors


def build_filmcraft_commands(
    project_name: str,
    recordings: list[Recording],
    imported: dict[str, int],
    width: int,
    height: int,
    fps: int,
) -> list[dict]:
    del project_name
    start = 0.0
    final_start = 0.0
    commands: list[dict] = []
    card_indices: list[int] = []
    for index, rec in enumerate(recordings):
        item = imported[str(rec.path)]
        if rec.kind in ("title", "end"):
            place_seconds = rec.final_seconds
        else:
            place_seconds = rec.raw_seconds
        params = {
            "item": item,
            "track": "V1",
            "seconds": round(start, 6),
            "duration": {"seconds": round(place_seconds, 6)},
            "insert": False,
            "video": True,
            "audio": True,
            "matchSequence": False,
        }
        if rec.source_in:
            params["sourceIn"] = {"seconds": rec.source_in}
        commands.append({"id": "timeline.place", "params": params})
        commands.append(
            {
                "id": "markers.addRange",
                "params": {
                    "time": round(final_start * TICKS),
                    "durationFrames": max(1, round(rec.final_seconds * fps)),
                    "name": rec.label,
                },
            }
        )
        if rec.kind == "scene" and abs(rec.speed - 100.0) > 1e-6:
            card_indices.append(index)
        start += place_seconds
        final_start += rec.final_seconds
    for index in reversed(card_indices):
        rec = recordings[index]
        commands.append(
            {
                "id": "clip.speedDuration",
                "params": {
                    "clips": [imported[str(rec.path)]],
                    "speed": round(rec.speed, 3),
                    "ripple": True,
                },
            }
        )
    return commands


def _invoke_filmcraft(
    args: list[str], commands: list[dict], log_path: Path
) -> list[dict]:
    serialized = "".join(
        json.dumps(command, ensure_ascii=False) + "\n" for command in commands
    )
    proc = subprocess.run(
        FILMCRAFT + args,
        input=serialized,
        capture_output=True,
        text=True,
    )
    with Path(log_path).open("a", encoding="utf-8") as log:
        log.write("$ filmcraft-cli " + " ".join(args) + "\n")
        log.write(serialized)
        log.write(proc.stdout)
        log.write(proc.stderr)
    if proc.returncode != 0:
        raise RuntimeError(f"filmcraft-cli failed ({proc.returncode}): {proc.stderr or proc.stdout}")
    results = [
        json.loads(line)
        for line in proc.stdout.splitlines()
        if line.lstrip().startswith("{")
    ]
    if any(not row.get("ok", False) for row in results):
        raise RuntimeError(f"filmcraft-cli command failed: {proc.stdout}")
    return results


def assemble_with_filmcraft(
    repo_root: Path,
    output_dir: Path,
    recordings: list[Recording],
    scenes: list[Scene],
    width: int,
    height: int,
    fps: int,
    log_path: Path,
) -> tuple[Path, Path]:
    del repo_root, scenes
    output_dir = Path(output_dir)
    clips_dir = output_dir / "clips"
    output_dir.mkdir(parents=True, exist_ok=True)
    project = output_dir / "prison-demo.fcproj"
    commands_path = output_dir / "commands.jsonl"
    project.unlink(missing_ok=True)
    Path(log_path).write_text("", encoding="utf-8")

    clips = [clips_dir / rec.path for rec in recordings]
    for clip in clips:
        if not clip.is_file():
            raise FileNotFoundError(f"missing recorded clip: {clip}")
    abs_paths = [str(clip.resolve()) for clip in clips]

    initial = [
        {"id": "file.newProject", "params": {"name": "PRISON DEMO"}},
        {
            "id": "file.newSequence",
            "params": {
                "name": "PRISON DEMO",
                "width": width,
                "height": height,
                "fps": fps,
                "video": 2,
                "audio": 2,
            },
        },
        {
            "id": "file.import",
            "params": {"paths": abs_paths, "imageSequence": False},
        },
    ]
    results = _invoke_filmcraft(
        ["--save-as", str(project), "run", "-"], initial, log_path
    )
    imported_result = next(
        (row for row in results if row.get("id") == "file.import"),
        None,
    )
    if imported_result is None:
        raise RuntimeError("filmcraft-cli did not return an import result")
    import_data = imported_result.get("result", {})
    if import_data.get("errors"):
        raise RuntimeError(f"FilmCraft import errors: {import_data['errors']}")
    items = import_data.get("items", [])
    if len(items) != len(recordings):
        raise RuntimeError(
            f"FilmCraft imported {len(items)} items, expected {len(recordings)}"
        )
    imported_by_abs = dict(zip(abs_paths, items))
    imported = {
        str(rec.path): imported_by_abs[str((clips_dir / rec.path).resolve())]
        for rec in recordings
    }

    follow_up = build_filmcraft_commands(
        "PRISON DEMO", recordings, imported, width, height, fps
    )
    placement = [c for c in follow_up if c["id"] != "clip.speedDuration"]
    _invoke_filmcraft(
        ["--project", str(project), "--save", "run", "-"], placement, log_path
    )

    sequence = _inspect_sequence(project, log_path)
    v1_names = {
        item.get("name"): item.get("clip")
        for track in sequence.get("video", [])
        if track.get("name") == "Video 1"
        for item in track.get("items", [])
    }
    clip_ids: dict[str, int] = {}
    for rec in recordings:
        clip_id = v1_names.get(rec.path.name)
        if clip_id is None:
            raise RuntimeError(
                f"placed clip {rec.path.name} was not found on Video 1"
            )
        clip_ids[str(rec.path)] = clip_id
    speed_commands = [
        c
        for c in build_filmcraft_commands(
            "PRISON DEMO", recordings, clip_ids, width, height, fps
        )
        if c["id"] == "clip.speedDuration"
    ]
    if speed_commands:
        _invoke_filmcraft(
            ["--project", str(project), "--save", "run", "-"],
            speed_commands,
            log_path,
        )
    all_commands = initial + placement + speed_commands
    with commands_path.open("w", encoding="utf-8") as out:
        for command in all_commands:
            out.write(json.dumps(command, ensure_ascii=False) + "\n")

    sequence = _inspect_sequence(project, log_path)
    v1_items = sorted(
        (
            item
            for track in sequence.get("video", [])
            if track.get("name") == "Video 1"
            for item in track.get("items", [])
        ),
        key=lambda item: item.get("start", 0),
    )
    if len(v1_items) != len(recordings):
        raise RuntimeError(
            f"timeline has {len(v1_items)} V1 clips, expected {len(recordings)}"
        )
    expected_start = 0.0
    for item, rec in zip(v1_items, recordings):
        if item.get("name") != rec.path.name:
            raise RuntimeError(
                f"timeline order mismatch: expected {rec.path.name}, found {item.get('name')}"
            )
        actual_start = item.get("start", 0) / TICKS
        actual_duration = item.get("duration", 0) / TICKS
        if abs(actual_start - expected_start) > 1.0 or abs(actual_duration - rec.final_seconds) > 1.0:
            raise RuntimeError(
                f"timeline mismatch for {rec.path.name}: start {actual_start:.2f}s "
                f"(expected {expected_start:.2f}s), duration {actual_duration:.2f}s "
                f"(expected {rec.final_seconds:.2f}s)"
            )
        expected_start += rec.final_seconds
    actual_total = sequence.get("durationFrames", 0) / fps
    if abs(actual_total - expected_start) > 1.0:
        raise RuntimeError(
            f"timeline total {actual_total:.2f}s does not match expected {expected_start:.2f}s"
        )
    return project, commands_path


def _inspect_sequence(project: Path, log_path: Path) -> dict:
    inspect = subprocess.run(
        FILMCRAFT + ["--project", str(project), "inspect", "sequence"],
        capture_output=True,
        text=True,
    )
    with Path(log_path).open("a", encoding="utf-8") as log:
        log.write("$ filmcraft-cli inspect sequence\n")
        log.write(inspect.stdout + inspect.stderr)
    if inspect.returncode != 0:
        raise RuntimeError(f"FilmCraft inspect failed: {inspect.stderr or inspect.stdout}")
    return json.loads(inspect.stdout)


def export_movie(
    project: Path,
    output: Path,
    log_path: Path,
    width: int = 640,
    height: int = 360,
    fps: int = 15,
    bitrate_kbps: int = 900,
) -> None:
    output = Path(output)
    output.unlink(missing_ok=True)
    command = {
        "id": "file.exportMedia",
        "params": {
            "path": str(output.resolve()),
            "format": "h264",
            "width": width,
            "height": height,
            "fps": fps,
            "bitrateKbps": bitrate_kbps,
            "bitrateMode": "vbr1Pass",
            "hardwareEncoding": "off",
            "audio": True,
            "wait": True,
        },
    }
    _invoke_filmcraft(
        ["--project", str(project), "--save", "run", "-"], [command], log_path
    )
    if not output.is_file() or output.stat().st_size == 0:
        raise RuntimeError(f"FilmCraft export did not produce {output}")


def frame_blank_reason(frame: Path) -> str | None:
    proc = subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            str(frame),
            "-vf",
            "signalstats,metadata=print:file=-",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return f"could not inspect frame ({proc.stderr.strip()})"
    stats: dict[str, float] = {}
    for line in proc.stdout.splitlines():
        if "=" in line and "lavfi.signalstats." in line:
            key, value = line.split("=", 1)
            try:
                stats[key.strip().rsplit(".", 1)[-1]] = float(value.strip())
            except ValueError:
                pass
    if not all(k in stats for k in ("YMIN", "YMAX", "YAVG")):
        return "missing luma statistics"
    ymin, ymax, yavg = stats["YMIN"], stats["YMAX"], stats["YAVG"]
    if ymax - ymin < 8 or yavg < 4 or yavg > 251:
        return f"black/blank frame (YAVG={yavg:.1f}, range={ymin:.0f}-{ymax:.0f})"
    return None


def verify_export(
    output: Path,
    expected_seconds: float,
    output_dir: Path,
    width: int = 640,
    height: int = 360,
    fps: int = 15,
) -> dict:
    output = Path(output)
    output_dir = Path(output_dir)
    probe = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            str(output),
        ],
        capture_output=True,
        text=True,
    )
    if probe.returncode != 0:
        raise RuntimeError(f"ffprobe failed for {output}: {probe.stderr.strip()}")
    data = json.loads(probe.stdout)
    video = next(
        (s for s in data.get("streams", []) if s.get("codec_type") == "video"), None
    )
    if video is None:
        raise RuntimeError(f"no video stream in {output}")
    rate = video.get("r_frame_rate", "0/1")
    num, _, den = rate.partition("/")
    actual_fps = float(num) / float(den or 1) if float(den or 1) else 0.0
    meta = {
        "duration": float(data.get("format", {}).get("duration", 0.0)),
        "width": int(video.get("width", 0)),
        "height": int(video.get("height", 0)),
        "fps": round(actual_fps, 3),
        "codec": video.get("codec_name"),
    }
    errors = check_metadata(meta, expected_seconds, width=width, height=height, fps=fps)
    review_dir = output_dir / "review"
    review_dir.mkdir(parents=True, exist_ok=True)
    frames: list[str] = []
    duration = meta["duration"]
    for index, fraction in enumerate((0.1, 0.3, 0.5, 0.7, 0.9), 1):
        t = duration * fraction
        frame = review_dir / f"frame-{index:02d}-{t:.1f}s.png"
        frame.unlink(missing_ok=True)
        proc = subprocess.run(
            [
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-ss",
                f"{t:.3f}",
                "-i",
                str(output),
                "-frames:v",
                "1",
                str(frame),
            ],
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0 or not frame.is_file() or frame.stat().st_size == 0:
            errors.append(f"failed to extract review frame at {t:.2f}s")
        else:
            blank_reason = frame_blank_reason(frame)
            if blank_reason:
                errors.append(f"review frame at {t:.2f}s: {blank_reason}")
            frames.append(str(frame))
    report = {
        "output": str(output),
        "expected_seconds": expected_seconds,
        "metadata": meta,
        "errors": errors,
        "frames": frames,
    }
    (output_dir / "verification.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    if errors:
        raise RuntimeError("export verification failed: " + "; ".join(errors))
    return report


def save_plan(
    path: Path,
    recordings: list[Recording],
    target_seconds: float,
    width: int,
    height: int,
    fps: int,
) -> None:
    payload = {
        "target_seconds": target_seconds,
        "width": width,
        "height": height,
        "fps": fps,
        "recordings": [
            {**asdict(rec), "path": str(rec.path)} for rec in recordings
        ],
    }
    Path(path).write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def load_plan(path: Path) -> tuple[list[Recording], dict]:
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    recordings = []
    for raw in data["recordings"]:
        recordings.append(
            Recording(
                kind=raw["kind"],
                scene_index=raw["scene_index"],
                label=raw["label"],
                path=Path(raw["path"]),
                raw_seconds=float(raw["raw_seconds"]),
                final_seconds=float(raw["final_seconds"]),
                speed=float(raw["speed"]),
                source_in=float(raw.get("source_in", 0.0)),
                game_seconds=float(raw.get("game_seconds", 0.0)),
            )
        )
    return recordings, data


def check_dependencies(binary: Path, need_capture: bool) -> None:
    needed = ["ffmpeg", "ffprobe"]
    if need_capture:
        needed += ["Xvfb"]
    missing = [name for name in needed if shutil.which(name) is None]
    if missing:
        raise RuntimeError("missing dependencies: " + ", ".join(missing))
    if not binary.is_file():
        raise FileNotFoundError(
            f"game binary not found: {binary} (run with --build or cargo build)"
        )
    probe = subprocess.run(
        FILMCRAFT + ["--version"], capture_output=True, text=True
    )
    if probe.returncode != 0:
        raise RuntimeError(
            "filmcraft-cli is not available via flatpak: "
            + (probe.stderr or probe.stdout).strip()
        )


def _resolve_binary(repo_root: Path, args) -> Path:
    if args.build:
        proc = subprocess.run(
            ["cargo", "build", "--release"], cwd=str(repo_root)
        )
        if proc.returncode != 0:
            raise RuntimeError("cargo build --release failed")
        return repo_root / "target/release/prison"
    if args.binary:
        path = Path(args.binary)
        return path if path.is_absolute() else repo_root / path
    release = repo_root / "target/release/prison"
    return release if release.is_file() else repo_root / "target/debug/prison"


def _audio_monitor() -> str | None:
    proc = subprocess.run(
        ["pactl", "get-default-sink"], capture_output=True, text=True
    )
    if proc.returncode != 0:
        return None
    sink = proc.stdout.strip()
    return f"{sink}.monitor" if sink else None


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Record the Prison demo and assemble it with FilmCraft."
    )
    parser.add_argument("--target-seconds", type=float, default=300.0)
    parser.add_argument("--output-dir", type=Path, default=Path("demo"))
    parser.add_argument("--record-only", action="store_true")
    parser.add_argument("--assemble-only", action="store_true")
    parser.add_argument("--binary", type=Path, default=None)
    parser.add_argument("--width", type=int, default=640)
    parser.add_argument("--height", type=int, default=360)
    parser.add_argument("--fps", type=int, default=15)
    parser.add_argument("--bitrate-kbps", type=int, default=900)
    parser.add_argument("--timescale", type=float, default=1.0)
    parser.add_argument("--audio", action="store_true")
    parser.add_argument("--build", action="store_true")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)
    if args.record_only and args.assemble_only:
        parser.error("--record-only and --assemble-only are mutually exclusive")
    repo_root = Path(__file__).resolve().parents[1]
    output_dir = args.output_dir
    if not output_dir.is_absolute():
        output_dir = repo_root / output_dir
    clips_dir = output_dir / "clips"
    plan_path = clips_dir / "plan.json"
    log_path = output_dir / "build.log"

    try:
        scenes = parse_scenes(repo_root / "src/scenes/mod.rs")
        if args.assemble_only:
            recorded, meta = load_plan(plan_path)
            target_seconds = float(meta["target_seconds"])
            width = int(meta.get("width", args.width))
            height = int(meta.get("height", args.height))
            fps = int(meta.get("fps", args.fps))
            measured = {str(rec.path): rec.raw_seconds for rec in recorded}
            final_plan = finalize_plan(recorded, measured, target_seconds)
            binary = _resolve_binary(repo_root, args)
            check_dependencies(binary, need_capture=False)
        else:
            plan = build_plan(scenes, args.target_seconds)
            binary = _resolve_binary(repo_root, args)
            check_dependencies(binary, need_capture=True)
            audio_monitor = _audio_monitor() if args.audio else None
            if args.audio and audio_monitor is None:
                print("[warn] audio capture unavailable; recording silent", file=sys.stderr)
            cfg = CaptureConfig(
                width=args.width,
                height=args.height,
                fps=args.fps,
                timescale=args.timescale,
                audio_device=audio_monitor,
            )
            audio_setting = "default" if audio_monitor else "none"
            output_dir.mkdir(parents=True, exist_ok=True)
            clips_dir.mkdir(parents=True, exist_ok=True)
            with temporary_settings(
                repo_root, args.width, args.height, audio_device=audio_setting
            ):
                recorded = record_all(
                    repo_root,
                    output_dir,
                    scenes,
                    plan,
                    cfg,
                    binary,
                    log=lambda msg: print(msg, flush=True),
                )
            measured = {str(rec.path): rec.raw_seconds for rec in recorded}
            save_plan(plan_path, recorded, args.target_seconds, args.width, args.height, args.fps)
            final_plan = finalize_plan(recorded, measured, args.target_seconds)
            target_seconds = args.target_seconds
            width, height, fps = args.width, args.height, args.fps
            if args.record_only:
                print(f"[done] recorded clips and plan: {plan_path}", flush=True)
                return 0

        output_dir.mkdir(parents=True, exist_ok=True)
        clips_dir.mkdir(parents=True, exist_ok=True)
        print(
            f"[assemble] {len(final_plan)} clips, target {target_seconds:.1f}s",
            flush=True,
        )
        project, commands_path = assemble_with_filmcraft(
            repo_root,
            output_dir,
            final_plan,
            scenes,
            width,
            height,
            fps,
            log_path,
        )
        output = output_dir / "prison-demo.mp4"
        print(
            f"[export] rendering H.264 {width}x{height} {fps}fps {args.bitrate_kbps}kbps…",
            flush=True,
        )
        export_movie(project, output, log_path, width, height, fps, args.bitrate_kbps)
        print("[verify] probing export and extracting review frames…", flush=True)
        report = verify_export(
            output, target_seconds, output_dir, width, height, fps
        )
        report["project"] = str(project)
        report["commands"] = str(commands_path)
        report["clips"] = [
            {
                "kind": r.kind,
                "scene_index": r.scene_index,
                "label": r.label,
                "path": f"clips/{r.path}",
                "raw_seconds": round(r.raw_seconds, 3),
                "final_seconds": round(r.final_seconds, 3),
                "speed": round(r.speed, 3),
            }
            for r in final_plan
        ]
        (output_dir / "verification.json").write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        meta = report["metadata"]
        print(
            f"[done] {output} ({meta['duration']:.1f}s, {meta['width']}x{meta['height']}, "
            f"{meta['fps']}fps, {meta['codec']})",
            flush=True,
        )
        return 0
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
