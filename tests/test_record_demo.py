import subprocess
import sys
import threading
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.record_demo import (  # noqa: E402
    CaptureConfig,
    Recording,
    Scene,
    allocate_card_seconds,
    build_filmcraft_commands,
    build_plan,
    check_metadata,
    ffmpeg_capture_cmd,
    finalize_plan,
    game_env,
    parse_scenes,
    pick_display,
    temporary_settings,
    wait_for_log_marker,
)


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


class CaptureHelperTests(unittest.TestCase):
    def test_game_env_sets_scene_auto_trace_timescale(self):
        env = game_env(0, auto=True, trace=True, timescale=1.5)
        self.assertEqual(env["PRISON_SCENE"], "0")
        self.assertEqual(env["PRISON_AUTO"], "1")
        self.assertEqual(env["PRISON_TRACE"], "1")
        self.assertEqual(env["PRISON_TIMESCALE"], "1.5")
        env2 = game_env(None, auto=False, trace=False, timescale=1.0)
        self.assertNotIn("PRISON_SCENE", env2)
        self.assertNotIn("PRISON_AUTO", env2)
        self.assertNotIn("PRISON_TRACE", env2)
        self.assertIn("PATH", env2)

    def test_temporary_settings_restores_existing_file(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            cfg = root / "settings.cfg"
            original = "render_width = 1280\nvsync = on\n"
            cfg.write_text(original, encoding="utf-8")
            with temporary_settings(root, 1920, 1080):
                text = cfg.read_text(encoding="utf-8")
                self.assertIn("render_width = 1920", text)
                self.assertIn("render_height = 1080", text)
                self.assertIn("gpu_validation = off", text)
                self.assertIn("vsync = off", text)
            self.assertEqual(cfg.read_text(encoding="utf-8"), original)

    def test_temporary_settings_restores_after_exception_and_removes_new_file(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            cfg = root / "settings.cfg"
            with self.assertRaises(RuntimeError):
                with temporary_settings(root, 1920, 1080):
                    self.assertTrue(cfg.exists())
                    raise RuntimeError("boom")
            self.assertFalse(cfg.exists())

    def test_ffmpeg_capture_cmd_contains_x11grab_and_audio_optional(self):
        cmd = ffmpeg_capture_cmd(
            ":97", Path("a.mp4"), CaptureConfig(width=1280, height=720, fps=24), duration=5
        )
        self.assertIn("x11grab", cmd)
        self.assertIn(":97.0", cmd)
        self.assertIn("1280x720", cmd)
        self.assertIn("-t", cmd)
        self.assertEqual(cmd[cmd.index("-t") + 1], "5")
        self.assertIn("24", cmd)
        self.assertNotIn("pulse", cmd)

        audio_cfg = CaptureConfig(audio_device="default.monitor")
        audio_cmd = ffmpeg_capture_cmd(":97", Path("b.mp4"), audio_cfg, None)
        self.assertIn("pulse", audio_cmd)
        self.assertIn("default.monitor", audio_cmd)

    def test_wait_for_log_marker_detects_phase_done(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            log = Path(d) / "game.log"
            log.write_text("t=1.0 phase=Explore\n", encoding="utf-8")
            proc = subprocess.Popen(["sleep", "2"])

            def writer():
                time.sleep(0.15)
                with log.open("a", encoding="utf-8") as f:
                    f.write("t=2.0 phase=Done\n")

            thread = threading.Thread(target=writer)
            thread.start()
            try:
                wait_for_log_marker(log, "phase=Done", proc, timeout=2.0)
            finally:
                thread.join()
                proc.terminate()
                proc.wait()

    def test_wait_for_log_marker_raises_when_process_exits_without_marker(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            log = Path(d) / "game.log"
            log.write_text("t=1.0 phase=Explore\n", encoding="utf-8")
            proc = subprocess.Popen(["true"])
            proc.wait()
            with self.assertRaisesRegex(RuntimeError, "game.log"):
                wait_for_log_marker(log, "phase=Done", proc, timeout=1.0)

    def test_wait_for_log_marker_raises_on_timeout(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            log = Path(d) / "game.log"
            log.write_text("t=1.0 phase=Explore\n", encoding="utf-8")
            proc = subprocess.Popen(["sleep", "2"])
            try:
                with self.assertRaisesRegex(RuntimeError, "timeout"):
                    wait_for_log_marker(log, "phase=Done", proc, timeout=0.15)
            finally:
                proc.terminate()
                proc.wait()

    def test_pick_display_skips_existing(self):
        self.assertEqual(pick_display({":90", ":91"}), ":92")
        self.assertRegex(pick_display(set()), r"^:\d+$")


class RecordingPlanTests(unittest.TestCase):
    def test_build_plan_order_title_scenes_end(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        plan = build_plan(scenes, 300.0)
        self.assertEqual(plan[0].kind, "title")
        self.assertEqual(plan[-1].kind, "end")
        self.assertEqual(
            [r.scene_index for r in plan if r.kind == "scene"], list(range(7))
        )
        self.assertAlmostEqual(plan[0].final_seconds, 6.0)
        self.assertAlmostEqual(plan[0].raw_seconds, 6.5)

    def test_finalize_plan_redistributes_to_hit_target(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        plan = build_plan(scenes, 300.0)
        playable = next(r for r in plan if r.kind == "scene" and r.scene_index == 0)
        measured = {str(playable.path): 55.0}
        out = finalize_plan(plan, measured, 300.0)
        total = sum(r.final_seconds for r in out)
        self.assertAlmostEqual(total, 300.0, places=6)
        card = next(r for r in out if r.kind == "scene" and r.scene_index == 1)
        self.assertEqual(card.raw_seconds, 5.0)
        self.assertAlmostEqual(card.speed, 500.0 / card.final_seconds)
        updated = next(r for r in out if r.kind == "scene" and r.scene_index == 0)
        self.assertAlmostEqual(updated.final_seconds, 55.0)

    def test_finalize_plan_requires_measurement_for_playable_scene(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        plan = build_plan(scenes, 300.0)
        with self.assertRaisesRegex(ValueError, "measurement"):
            finalize_plan(plan, {}, 300.0)

    def test_finalize_plan_compresses_slow_playable_capture_to_sim_time(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        plan = build_plan(scenes, 300.0)
        playable = next(r for r in plan if r.kind == "scene" and r.scene_index == 0)
        playable.game_seconds = 50.0
        measured = {str(playable.path): 362.0}
        out = finalize_plan(plan, measured, 300.0)
        updated = next(r for r in out if r.kind == "scene" and r.scene_index == 0)
        self.assertEqual(updated.raw_seconds, 362.0)
        self.assertAlmostEqual(updated.final_seconds, 53.0)
        self.assertAlmostEqual(updated.speed, 362.0 / 53.0 * 100.0)
        self.assertAlmostEqual(sum(r.final_seconds for r in out), 300.0, places=6)

    def test_build_plan_errors_when_target_too_short(self):
        scenes = parse_scenes(ROOT / "src/scenes/mod.rs")
        with self.assertRaises(ValueError):
            build_plan(scenes, 10.0)


class FilmCraftAssemblyTests(unittest.TestCase):
    def test_check_metadata_accepts_target_within_tolerance(self):
        meta = {
            "duration": 300.5,
            "width": 1920,
            "height": 1080,
            "fps": 30.0,
            "codec": "h264",
        }
        self.assertEqual(check_metadata(meta, 300.0), [])

    def test_check_metadata_reports_duration_resolution_fps_codec(self):
        meta = {
            "duration": 200.0,
            "width": 1280,
            "height": 720,
            "fps": 24.0,
            "codec": "hevc",
        }
        errors = check_metadata(meta, 300.0)
        self.assertEqual(len(errors), 4)

    def test_build_filmcraft_commands_places_timeline_and_markers(self):
        recs = [
            Recording("title", None, "타이틀", Path("t.mp4"), 6.5, 6.0, 100.0),
            Recording("scene", 0, "기상", Path("s0.mp4"), 55.0, 55.0, 100.0),
            Recording(
                "scene",
                1,
                "감옥의 일상",
                Path("s1.mp4"),
                5.0,
                37.0,
                5.0 / 37.0 * 100.0,
            ),
            Recording("end", None, "DEMO COMPLETE", Path("e.mp4"), 6.0, 6.0, 100.0),
        ]
        imported = {str(r.path): i + 1 for i, r in enumerate(recs)}
        cmds = build_filmcraft_commands("demo", recs, imported, 1920, 1080, 30)
        place = [c for c in cmds if c["id"] == "timeline.place"]
        self.assertEqual(len(place), 4)
        self.assertEqual(place[0]["params"]["duration"], {"seconds": 6.0})
        self.assertAlmostEqual(place[1]["params"]["seconds"], 6.0)
        self.assertEqual(place[1]["params"]["duration"], {"seconds": 55.0})
        self.assertAlmostEqual(place[2]["params"]["seconds"], 61.0)
        self.assertAlmostEqual(place[3]["params"]["seconds"], 66.0)
        self.assertTrue(any(c["id"] == "markers.addRange" for c in cmds))
        speeds = [c for c in cmds if c["id"] == "clip.speedDuration"]
        self.assertEqual(len(speeds), 1)
        self.assertTrue(speeds[0]["params"]["ripple"])
        self.assertEqual(speeds[0]["params"]["clips"], [imported[str(recs[2].path)]])
        self.assertAlmostEqual(speeds[0]["params"]["speed"], 13.514)


class CliTests(unittest.TestCase):
    def test_cli_defaults_to_low_quality_draft(self):
        from tools.record_demo import build_arg_parser

        args = build_arg_parser().parse_args([])
        self.assertEqual(args.width, 640)
        self.assertEqual(args.height, 360)
        self.assertEqual(args.fps, 15)
        self.assertEqual(args.bitrate_kbps, 900)

    def test_cli_rejects_short_target_before_recording(self):
        proc = subprocess.run(
            [
                sys.executable,
                str(ROOT / "tools/record_demo.py"),
                "--target-seconds",
                "5",
            ],
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("target", proc.stderr.lower())


if __name__ == "__main__":
    unittest.main()
