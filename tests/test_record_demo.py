import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.record_demo import Scene, allocate_card_seconds, parse_scenes  # noqa: E402


class SceneParsingTests(unittest.TestCase):
    def test_parse_scenes_reads_order_titles_beats_playable(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        self.assertEqual([s.index for s in scenes], list(range(7)))
        self.assertEqual(scenes[0].time, "00:00")
        self.assertEqual(scenes[0].title, "기상")
        self.assertTrue(scenes[0].playable)
        self.assertFalse(scenes[1].playable)
        self.assertEqual(len(scenes[0].beats), 4)
        self.assertEqual(len(scenes[1].beats), 4)
        self.assertIn("침대 · 세면대 · 철창 문 · 창문 상호작용", scenes[0].beats)

    def test_parse_scenes_rejects_missing_scene_entry(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "mod.rs"
            p.write_text("pub const SCENES: &[SceneInfo] = &[];\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                parse_scenes(p)

    def test_allocate_card_seconds_splits_remaining_time(self):
        self.assertAlmostEqual(allocate_card_seconds(300.0, 80.0, 6), 220.0 / 6)

    def test_allocate_card_seconds_rejects_nonpositive_remainder(self):
        with self.assertRaises(ValueError):
            allocate_card_seconds(60.0, 80.0, 6)

    def test_allocate_card_seconds_rejects_zero_cards(self):
        with self.assertRaises(ValueError):
            allocate_card_seconds(300.0, 80.0, 0)


if __name__ == "__main__":
    unittest.main()
