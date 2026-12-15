"""Automated recorder for the EVERWORLD: PRISON demo.

Records each demo segment inside a dedicated Xvfb display with ffmpeg,
then assembles and exports a FilmCraft project through filmcraft-cli.
"""

from __future__ import annotations

import re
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
