"""Build the motion lab against the same game and renderer, without touching game files."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def build(directory, version="v6"):
    if version not in ("v6", "v7", "v8"):
        raise ValueError(version)
    directory.mkdir(parents=True, exist_ok=True)
    if not (directory / "assets").exists():
        (directory / "assets").symlink_to(ROOT / "assets", target_is_directory=True)
    bank = directory / "stage"
    src = bank / "src"
    (src / "character").mkdir(parents=True, exist_ok=True)
    (directory / "frames").mkdir(exist_ok=True)
    manifest = (ROOT / "Cargo.toml").read_text().replace('name = "prison"', 'name = "prison-motion-review"')
    manifest = manifest.replace("../atlas/crates/atlas", str(ROOT.parent / "atlas/crates/atlas"))
    (bank / "Cargo.toml").write_text(manifest)
    shutil.copyfile(ROOT / "build.rs", bank / "build.rs")
    if not (bank / "third_party").exists():
        (bank / "third_party").symlink_to(ROOT / "third_party", target_is_directory=True)
    for file in ["assets.rs", "character/hem.rs"]:
        shutil.copyfile(ROOT / "src" / file, src / file)
    avatar = (ROOT / "src/character/avatar.rs").read_text()
    (src / "character/avatar.rs").write_text(avatar.replace('"custom/block09/hero.glb"', "crate::HERO"))
    code = (ROOT / "src/character.rs").read_text()
    code += """
impl Character {
    pub fn review_source(&self) -> &Pose { &self.src }
    pub fn review_pose(&self) -> &Pose { &self.pose }
}
impl Rig {
    pub fn active_hem(&self) -> bool { self.hem.is_some() }
}
"""
    (src / "character.rs").write_text(code)
    stage = (HERE / "stage.rs").read_text().replace("/v6/hero.glb", f"/{version}/hero.glb")
    (src / "main.rs").write_text(stage)
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"))
    subprocess.run(
        ["cargo", "build", "--offline", "--manifest-path", str(bank / "Cargo.toml")], env=env, check=True
    )
    shutil.copy(ROOT / "target/debug/prison-motion-review", directory / "review")
    (directory / "settings.cfg").write_text(
        "render_width = 1280\nrender_height = 720\nvsync = off\ngpu_validation = on\nshadow_resolution = 1536\n"
    )


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), *sys.argv[2:])
