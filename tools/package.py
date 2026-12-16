#!/usr/bin/env python3
"""Build the shippable Linux archive of Prison.

    python3 tools/package.py [--out dist] [--skip-build] [--no-check] [--display]

1. `cargo build --profile dist` (LTO, stripped).
2. `prison --bake`: the game loads everything it uses once and writes it,
   pre-cooked, into data/prison.apak. Only what the game actually loads goes
   in: no source assets, art, previews or tools.
3. Assembles prison-<version>-linux-x86_64/: the executable, the pack,
   README.txt, CREDITS.txt (generated from the files the pack was baked
   from: every one must have a credit below, or packaging fails) and the
   license texts (engine, compiled-in third-party code, Rust crates, font).
4. Writes prison-<version>-linux-x86_64.tar.gz.
5. Check: unpacks it into a temporary folder and starts it from elsewhere,
   with an empty home, to prove it runs on its own data only.

Baking and the check open a window; they run under xvfb-run when it is
installed (headless, software Vulkan) unless --display is given.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ENGINE = (ROOT / "../atlas").resolve()
TARGET = "x86_64-unknown-linux-gnu"

# Source-path prefix (as baked) → credit. Order matters: first match wins.
CREDITS = [
    ("fab/abandoned_prison_props/", "Abandoned Prison — Horror Props Bundle by SAMOOSAA\n"
     "  https://www.fab.com/listings/fd932a37-34be-4f65-8672-ef037b1db30a\n"
     "  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — unmodified"),
    ("fab/psx_prison_cell_block/", "PSX Prison Kit Free – Cell Block Sampler by heyheythere\n"
     "  https://www.fab.com/listings/2f67f093-6906-4980-9b9a-9736c565fb32\n"
     "  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — unmodified"),
    ("fab/free_nomad/", "Free Nomad by Paul N\n"
     "  https://www.fab.com/listings/a0074d85-ecdc-4459-b8dc-d4cc8eae179f\n"
     "  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — modified: converted to glTF,\n"
     "  rescaled to meters, textures repacked, materials rebuilt"),
    ("fab/mall_cop_animated/", "Mall Cop — Animated by Tony Flanagan\n"
     "  https://www.fab.com/listings/c83c5052-990e-4ceb-a1e9-93dfc15f4ae6\n"
     "  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — unmodified"),
    ("fab/free_prison_cell_sampler/", "Free Prison Cell Sampler by AssetsFactory\n"
     "  https://www.fab.com/listings/80019141-882a-4015-95de-660b36e051fb\n"
     "  Fab Standard License"),
    ("sierra/", "Foliage atlas from Sierra Water by Rehan\n"
     "  https://patch.gg/rehan/sierra-water\n"
     "  CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — modified: converted to PNG,\n"
     "  transparent texels filled from the nearest leaf colour"),
    ("polyhaven/", "Textures and models from Poly Haven (https://polyhaven.com) — CC0"),
    ("animations/kinemiq/", "Animations: KinemIQ Free Game Animations (https://kinemiq.itch.io/free-game-animations) — CC0"),
    ("fonts/notosanskr", "Noto Sans KR — SIL Open Font License 1.1 (licenses/OFL-NotoSansKR.txt)"),
    ("custom/", "Characters and the cell window: made for this game in Blender from CC0 sources\n"
     "  (VitruvianGodot, Blender Studio Human Base Meshes v1.4.1, Poly Haven textures)"),
    ("sounds/", "Sound effects: made for this game"),
]


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run(cmd, check=True, **kw)


def headless(cmd, display):
    """Wraps a command that opens a window."""
    if display or not shutil.which("xvfb-run"):
        if not os.environ.get("DISPLAY"):
            sys.exit("no display: install xvfb (xvfb-run) or run in a desktop session")
        return cmd
    return ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24", *cmd]


def credits_for(sources):
    """CREDITS.txt from the baked source list; fails on anything uncredited."""
    used, missing = {}, []
    for s in sources:
        hit = next((c for p, c in CREDITS if s.startswith(p)), None)
        if hit is None:
            missing.append(s)
        else:
            used.setdefault(hit, 0)
            used[hit] += 1
    if missing:
        sys.exit("no credit for these baked files (add them to CREDITS in tools/package.py):\n  " + "\n  ".join(missing))
    lines = [
        "Prison — credits",
        "",
        "Built on the ATLAS engine (Apache License 2.0, licenses/ATLAS-LICENSE.txt).",
        "Cloth simulation: tinyNeDO (Apache License 2.0, licenses/tinyNeDO-LICENSE.txt, licenses/tinyNeDO-NOTICE.txt).",
        "",
        "Third-party content in data/prison.apak:",
        "",
    ]
    for _, credit in CREDITS:
        if credit in used:
            lines += [credit, ""]
    return "\n".join(lines)


def crate_licenses(dest):
    """License files of every crates.io package compiled into the game."""
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET],
        cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, todo = set(), [meta["resolve"]["root"]]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):  # normal deps only
                todo.append(d["pkg"])
    names = []
    for i in sorted(seen):
        p = pkgs[i]
        if p["source"] is None:  # our own path crates
            continue
        src = Path(p["manifest_path"]).parent
        files = [f for f in src.iterdir() if re.match(r"(LICEN[SC]E|COPYING|NOTICE)", f.name, re.I)]
        if not files:
            sys.exit(f"crate {p['name']} {p['version']} ships no license file")
        for f in files:
            shutil.copy(f, dest / f"{p['name']}-{f.name}")
        names.append(f"{p['name']} {p['version']} ({p['license']})")
    return names


def glibc_floor(exe):
    out = subprocess.run(["objdump", "-T", str(exe)], check=True, capture_output=True, text=True).stdout
    versions = {tuple(int(x) for x in v.split(".")) for v in re.findall(r"GLIBC_(\d+\.\d+(?:\.\d+)?)", out)}
    return ".".join(map(str, max(versions))) if versions else "?"


def check(archive, display):
    """Runs the packaged game from a scratch folder with an empty home."""
    with tempfile.TemporaryDirectory(prefix="prison-check-") as tmp:
        tmp = Path(tmp)
        with tarfile.open(archive) as t:
            t.extractall(tmp / "unpacked", filter="data")
        (game,) = (tmp / "unpacked").iterdir()
        home = tmp / "home"
        home.mkdir()
        env = {k: v for k, v in os.environ.items() if not k.startswith(("PRISON_", "ATLAS_", "XDG_"))}
        env.update(HOME=str(home), ATLAS_EXIT_AFTER_FRAMES="30", PRISON_SCENE="1", PRISON_AUTO="1")
        cwd = tmp / "elsewhere"
        cwd.mkdir()
        log = tmp / "log.txt"
        with open(log, "w") as f:
            code = subprocess.run(headless([str(game / "prison")], display), cwd=cwd, env=env, stdout=f, stderr=subprocess.STDOUT).returncode
        text = log.read_text(errors="replace")
        problems = []
        if code != 0:
            problems.append(f"exit code {code}")
        for needle in ("game data:", "scene → 1"):
            if needle not in text:
                problems.append(f"log lacks `{needle}`")
        problems += [l for l in text.splitlines() if " ERROR " in l or "fatal" in l or "not in the game data" in l]
        if any(cwd.iterdir()):
            problems.append(f"wrote into the working directory: {[p.name for p in cwd.iterdir()]}")
        if not (home / ".config/prison/settings.cfg").is_file():
            problems.append("settings were not created in ~/.config/prison/")
        if problems:
            print(text[-4000:])
            sys.exit("check failed:\n  " + "\n  ".join(problems))
        print("check: ok (ran from a scratch folder on the packaged data only)")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", default="dist", help="output folder (default dist/)")
    ap.add_argument("--skip-build", action="store_true", help="reuse target/dist/prison")
    ap.add_argument("--no-check", action="store_true", help="skip running the packaged game")
    ap.add_argument("--display", action="store_true", help="bake/check on the real display instead of xvfb")
    a = ap.parse_args()

    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    name = f"prison-{version}-linux-x86_64"
    out = (ROOT / a.out).resolve()
    stage = out / name
    exe = ROOT / "target/dist/prison"

    if not a.skip_build:
        run(["cargo", "build", "--profile", "dist"], cwd=ROOT)
    if stage.exists():
        shutil.rmtree(stage)
    (stage / "data").mkdir(parents=True)
    (stage / "licenses").mkdir()

    pack = stage / "data/prison.apak"
    run(headless([str(exe), "--bake", str(pack)], a.display), cwd=ROOT)
    sources_file = pack.with_suffix(".sources.txt")
    sources = [s for s in sources_file.read_text().splitlines() if s]
    sources_file.unlink()

    shutil.copy2(exe, stage / "prison")
    glibc = glibc_floor(stage / "prison")
    (stage / "README.txt").write_text((ROOT / "packaging/README.txt").read_text().replace("{version}", version).replace("{glibc}", glibc))
    (stage / "CREDITS.txt").write_text(credits_for(sources))
    lic = stage / "licenses"
    for f in (ROOT / "packaging/licenses").iterdir():
        shutil.copy(f, lic / f.name)
    shutil.copy(ENGINE / "LICENSE", lic / "ATLAS-LICENSE.txt")
    shutil.copy(ROOT / "third_party/tiny_nedo/LICENSE", lic / "tinyNeDO-LICENSE.txt")
    shutil.copy(ROOT / "third_party/tiny_nedo/NOTICE", lic / "tinyNeDO-NOTICE.txt")
    crates = crate_licenses(lic)

    archive = out / f"{name}.tar.gz"
    print(f"+ tar {archive.name}", flush=True)
    with tarfile.open(archive, "w:gz", compresslevel=6) as t:
        t.add(stage, arcname=name)

    size = lambda p: p.stat().st_size / 1048576
    print(f"\n{archive}  {size(archive):.0f} MiB  (pack {size(pack):.0f} MiB, {len(sources)} source files)")
    print(f"needs glibc {glibc}+; crates: {', '.join(crates)}")
    if not a.no_check:
        check(archive, a.display)


if __name__ == "__main__":
    main()
