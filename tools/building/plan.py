"""Master plan of the prison: one walled compound in the "telephone-pole"
layout of most American state and federal prisons built from the 1930s to
the 1970s, with Auburn-style multi-tier cell houses (see docs/prison-plan.md
for the references in arts/).

A long main corridor ("the spine") runs north from the main yard to the
control center at the front gate. Cell houses branch off it to the west and
east like the arms of a telephone pole, each with an exercise court on its
north side; the shared facilities (mess hall, laundry, bathhouse,
infirmary, segregation unit, industries) branch off it too. A concrete wall
with towers closes the compound; the administration building and the
visitor/staff parking sit outside the front gate.

This file is the single source of the layout:

    python3 tools/building/plan.py            # writes src/plan.rs
    blender -b -P tools/blender/prison.py ... # builds the compound from it

Axes are the game's: +X east, +Y up, +Z north, meters. Building floors are
at y = 0, the ground outside at y = GROUND. Entries marked `rust` are built
by the game itself (src/level.rs, src/areas.rs); Blender leaves their
footprints alone.
"""

from pathlib import Path

GROUND = -0.2

# Cell house module (src/level.rs): cell pitch, depth, height, tier height,
# hall depth and the wall between cells.
CELL_W = 2.6
WALL = 0.2
PITCH = CELL_W + WALL
CELL_D = 4.0
CELL_H = 2.9
TIER = 3.2
HALL_D = 10.0
# Big cell houses add a bay at each end of the rows for the stairs and the
# officers' station.
END_BAY = 3.0

# Main corridor (inner faces). The game builds it up to SPINE_RUST_END
# (with the crash gate there); Blender builds the rest.
SPINE = dict(x0=15.5, x1=21.68, z0=-1.7, z1=204.0, h=4.0)
SPINE_RUST_END = 35.0
SPINE_DOOR_W = 3.2
# Sections of the corridor between crash gates (the sim's corridor places).
SPINE_SECTIONS = [(-1.7, 35.0), (35.0, 72.0), (72.0, 108.0), (108.0, 144.0), (144.0, 180.0), (180.0, 204.0)]

# Perimeter wall (center line), height and the towers on it.
PERIMETER = dict(x0=-74.0, x1=114.0, z0=-36.3, z1=224.0, h=6.5, t=0.6)
TOWERS = [
    (-74.0, -36.3), (114.0, -36.3), (-74.0, 224.0), (114.0, 224.0),
    (-74.0, 94.0), (114.0, 94.0), (-74.0, 30.0), (114.0, 30.0), (-74.0, 160.0), (114.0, 160.0),
    (-28.0, 224.0), (70.0, 224.0),
]
# Vehicle sally port through the east wall (z range).
VEHICLE_GATE = (180.0, 190.0)


def block(number, cx, z0, cells_each_side, tiers, side, rust=False):
    row_x = (cells_each_side + 0.5) * PITCH
    hall_x = 15.0 if rust else row_x + END_BAY
    return dict(
        number=number, cx=cx, z0=z0, c=cells_each_side, tiers=tiers, side=side, rust=rust,
        row_x=row_x, hall_x=hall_x, roof=2.2 + tiers * TIER,
        x0=cx - hall_x, x1=cx + hall_x, zs=z0 - CELL_D - WALL, zn=z0 + HALL_D + CELL_D + WALL,
    )


# Big houses: 25 cells a row, two rows, three tiers (150 cells, like
# Alcatraz's B and C blocks). West houses end at the spine's west wall,
# east houses start at its east wall.
_BIG = (12, 3)
_W_CX = SPINE["x0"] - 0.5 - ((_BIG[0] + 0.5) * PITCH + END_BAY)
_E_CX = 22.0 + (_BIG[0] + 0.5) * PITCH + END_BAY
_SLOTS = [148.0, 112.0, 76.0, 40.0]
BLOCKS = []
for i, z0 in enumerate(_SLOTS):
    BLOCKS.append(block(2 * i + 1, _W_CX, z0, *_BIG, "W"))
    BLOCKS.append(block(2 * i + 2, _E_CX, z0, *_BIG, "E"))
BLOCKS.append(block(9, 0.0, 0.0, 5, 2, "W", rust=True))


def room(key, x0, x1, z0, z1, h, rust=False, sim=None, door=None, **extra):
    """A building (or room) footprint. `door`: (side, from, to) of its
    entrance, side as in src/arch.rs (0 west, 1 east, 2 south, 3 north)."""
    return dict(key=key, x0=x0, x1=x1, z0=z0, z1=z1, h=h, rust=rust, sim=sim, door=door, **extra)


FACILITIES = [
    room("mess", 22.0, 50.0, -2.0, 16.0, 6.0, rust=True, sim="mess"),
    room("laundry", 22.0, 38.0, 20.0, 34.0, 4.2, rust=True, sim="laundry"),
    room("service_corridor", 22.0, 38.0, 16.3, 19.7, 3.2, rust=True),
    room("utility", 34.0, 42.0, -35.8, -32.0, 4.0, rust=True),
    room("food_store", 50.6, 70.0, -2.0, 16.0, 5.0, door=(1, 4.0, 8.0)),
    room("bathhouse", 6.0, 15.0, 20.0, 31.0, 3.6, sim="showers", door=(1, 24.0, 27.0)),
    room("infirmary", -12.0, 15.0, 178.0, 196.0, 4.2, sim="infirmary", door=[(1, 185.4, 188.6), (3, 5.0, 7.5)]),
    room("segregation", -52.0, -31.0, 178.0, 196.0, 4.5, sim="security", door=(3, -36.0, -33.0)),
    # Programs: the chapel and the library, off the north corridor.
    room("chapel", -30.6, -21.8, 178.0, 196.0, 5.0, sim="chapel", door=(3, -27.4, -25.0)),
    room("library", -21.4, -12.4, 178.0, 196.0, 4.2, sim="library", door=(3, -18.2, -15.8)),
    room("north_corridor", -52.0, 15.2, 196.5, 199.7, 3.6),
    room("industries", 22.0, 96.0, 176.0, 200.0, 8.0, sim="workshop", door=(0, 186.4, 189.6)),
    room("control", 4.0, 33.0, 204.3, 215.0, 4.5, door=[(2, 15.5, 21.68), (3, 16.8, 20.4), (1, 208.4, 210.8)]),
    # Visiting room: booths with glass and phones, east of the control center.
    room("visitation", 33.6, 50.0, 204.3, 215.0, 4.2, sim="visitation", door=(0, 208.4, 210.8)),
    room("gatehouse", 4.0, 33.0, 215.6, 232.0, 7.0, door=[(2, 16.8, 20.4), (3, 16.8, 20.4)]),
    room("admin", -12.0, 50.0, 240.0, 258.0, 10.5, sim="staff", door=(3, 17.0, 21.0)),
]

# Fenced exercise courts on the north side of each cell house.
COURTS = []
for b in BLOCKS:
    if b["rust"]:
        COURTS.append(dict(x0=-15.0, x1=5.6, z0=14.6, z1=35.4))
    else:
        # Up to the next house north (36 m slots) or the facilities row.
        z1 = min(b["z0"] + 36.0 - CELL_D - WALL - 0.6, 175.4)
        COURTS.append(dict(x0=b["x0"] + 4.0, x1=b["x1"] - 4.0, z0=b["zn"] + 0.6, z1=z1))

# Main yard (built by src/areas.rs) and the recreation fields by it.
YARD = dict(x0=-32.0, x1=32.0, z0=-22.0, z1=-4.2)
FIELDS = [
    dict(kind="track", x0=48.0, x1=106.0, z0=-31.0, z1=-8.0),
    dict(kind="courts", x0=-68.0, x1=-36.0, z0=-30.0, z1=-8.0),
]

# Inner patrol road (inside the wall) and the front approach outside.
ROAD_W = 6.0
ROAD_INSET = 4.0


def place_sites():
    """Sim places that come from the plan: (key, center x, z, half x, z)."""
    out = []
    for f in FACILITIES:
        if f["sim"]:
            out.append((f["sim"], (f["x0"] + f["x1"]) / 2, (f["z0"] + f["z1"]) / 2, (f["x1"] - f["x0"]) / 2, (f["z1"] - f["z0"]) / 2))
    return out


def rust_source():
    f32 = lambda v: f"{v:.2f}" if abs(v - round(v, 2)) < 1e-9 else f"{v}"
    lines = [
        "//! Generated by tools/building/plan.py from the prison's master plan.",
        "//! Do not edit; change the plan and run `python3 tools/building/plan.py`.",
        "",
        "/// A cell house: center x, hall south edge z, size, and the hall's",
        "/// half length (the rows plus the end bays).",
        "#[derive(Clone, Copy, Debug)]",
        "pub struct HouseSite {",
        "    pub number: u8,",
        "    pub cx: f32,",
        "    pub z0: f32,",
        "    pub cells_each_side: i32,",
        "    pub tiers: u8,",
        "    pub hall_half_x: f32,",
        "}",
        "",
        "/// Cell houses by number (1 first). Block 09 is the game's own.",
        f"pub const HOUSES: [HouseSite; {len(BLOCKS)}] = [",
    ]
    for b in sorted(BLOCKS, key=lambda b: b["number"]):
        lines.append(
            f"    HouseSite {{ number: {b['number']}, cx: {f32(b['cx'])}, z0: {f32(b['z0'])}, cells_each_side: {b['c']}, tiers: {b['tiers']}, hall_half_x: {f32(b['hall_x'])} }},"
        )
    lines += [
        "];",
        "",
        "/// Main corridor inner faces (x0, x1) and its sections between crash",
        "/// gates (z0, z1), south to north.",
        f"pub const SPINE_X: (f32, f32) = ({f32(SPINE['x0'])}, {f32(SPINE['x1'])});",
        f"pub const SPINE_SECTIONS: [(f32, f32); {len(SPINE_SECTIONS)}] = [{', '.join(f'({f32(a)}, {f32(b)})' for a, b in SPINE_SECTIONS)}];",
        f"pub const SPINE_RUST_END: f32 = {f32(SPINE_RUST_END)};",
        "",
        "/// Facilities the sim knows: (place key, center x, z, half x, z).",
        f"pub const SITES: [(&str, f32, f32, f32, f32); {len(place_sites())}] = [",
    ]
    for key, x, z, hx, hz in place_sites():
        lines.append(f'    ("{key}", {f32(x)}, {f32(z)}, {f32(hx)}, {f32(hz)}),')
    lines += ["];", ""]
    return "\n".join(lines)


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "src/plan.rs"
    out.write_text(rust_source())
    print(f"wrote {out}")
