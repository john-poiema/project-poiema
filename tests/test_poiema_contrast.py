#!/usr/bin/env python3
"""
Verification & QA test suite for Project Poiema Contrast-Aware Theme Engine (poiema-contrast).

Covers Section 6 of the Technical Specification plus unit & integration tests:
- Ribbon (dark) wallpaper -> dark-bg, #F8FAFC, white glyphs, CR >= 7.0:1
- Dawn (light) wallpaper -> light-bg, #1F242B, charcoal glyphs, CR >= 7.0:1
- Mid-tone & split bright-horizon/dark-forest wallpapers -> scrim fallback, >= 4.5:1 (AA) / >= 7.0:1 (AAA)
- Hysteresis band [0.18, 0.24] prevents flicker
- Missing/corrupt wallpaper -> warning logged, exits 0 with preset fallback polarity
- Hash cache skips unchanged recomputation & --force bypasses cache
- --undo restores previous contrast state and COSMIC panel opacity
- --dry-run writes zero files
- End-to-end poiema-apply-theme hook invokes poiema-contrast --force
- Performance target: cold run < 150 ms on real bundled 2720x1530 JPEGs
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from PIL import Image

REPO_ROOT = Path(__file__).resolve().parent.parent
CONTRAST_BIN = REPO_ROOT / "files" / "usr" / "bin" / "poiema-contrast"
APPLY_THEME_BIN = REPO_ROOT / "files" / "usr" / "bin" / "poiema-apply-theme"
EASY_BAR_BIN = REPO_ROOT / "files" / "usr" / "bin" / "poiema-easy-bar"
THEMES_DIR = REPO_ROOT / "files" / "usr" / "share" / "poiema" / "themes"
SYMBOLIC_DIR = REPO_ROOT / "files" / "usr" / "share" / "icons" / "poiema" / "symbolic"
BUNDLED_DAY_WP = REPO_ROOT / "system_files" / "usr" / "share" / "backgrounds" / "poiema" / "8cec96f2.jpeg"
BUNDLED_SUNSET_WP = REPO_ROOT / "system_files" / "usr" / "share" / "backgrounds" / "poiema" / "9e0da3dc.jpeg"


def load_contrast_module():
    spec = importlib.util.spec_from_loader(
        "poiema_contrast",
        importlib.machinery.SourceFileLoader("poiema_contrast", str(CONTRAST_BIN)),
    )
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules["poiema_contrast"] = mod
    spec.loader.exec_module(mod)
    return mod


pc = load_contrast_module()


def make_solid_image(path: Path, rgb: tuple[int, int, int], size=(640, 360)) -> Path:
    img = Image.new("RGB", size, rgb)
    img.save(path, format="PNG")
    return path


def make_split_horizon_image(path: Path, size=(640, 360)) -> Path:
    """Create a busy high-contrast photo: bright horizon left half, dark forest right half."""
    img = Image.new("RGB", size, (235, 240, 248))
    pixels = img.load()
    w, h = size
    for y in range(h):
        for x in range(w):
            if x >= w // 2:
                pixels[x, y] = (18, 36, 22)  # dark pine forest
            else:
                pixels[x, y] = (232, 238, 246)  # bright sky/horizon
    img.save(path, format="PNG")
    return path


class TestPoiemaContrastUnit(unittest.TestCase):
    def test_wcag_luminance_anchors(self):
        self.assertAlmostEqual(pc.relative_luminance_rgb(0, 0, 0), 0.0, places=5)
        self.assertAlmostEqual(pc.relative_luminance_rgb(255, 255, 255), 1.0, places=5)
        self.assertAlmostEqual(pc.CRISP_WHITE_LUM, 0.9535, places=3)
        self.assertAlmostEqual(pc.CHARCOAL_LUM, 0.0173, places=3)
        self.assertAlmostEqual(pc.contrast_ratio(1.0, 0.0), 21.0, places=4)

    def test_ribbon_dark_wallpaper_aaa(self):
        """QA #1: Ribbon (dark) wallpaper -> dark-bg, #F8FAFC, white glyphs, CR >= 7.0:1."""
        with tempfile.TemporaryDirectory() as tmp:
            wp = make_solid_image(Path(tmp) / "ribbon.png", (18, 24, 38))
            rgb = pc.sample_wallpaper_rgb(str(wp), "bottom", 0.08)
            l_bg, p10, p90 = pc.compute_band_luminance_from_rgb_bytes(rgb)
            dec = pc.evaluate_contrast(
                l_bg, p10, p90,
                prev_mode=None, preset="easy-read", desktop="cosmic",
                edge="bottom", band_pct=0.08, target_cr=7.0,
                wallpaper_path=str(wp), wallpaper_hash="h1",
            )
            self.assertEqual(dec.mode, "dark-bg")
            self.assertEqual(dec.fg_hex, "#F8FAFC")
            self.assertEqual(dec.icon_variant, "white")
            self.assertGreaterEqual(dec.contrast_ratio, 7.0)
            self.assertFalse(dec.scrim_required)

    def test_dawn_light_wallpaper_aaa(self):
        """QA #2: Dawn (light) wallpaper -> light-bg, #1F242B, charcoal glyphs, CR >= 7.0:1."""
        with tempfile.TemporaryDirectory() as tmp:
            wp = make_solid_image(Path(tmp) / "dawn.png", (226, 236, 248))
            rgb = pc.sample_wallpaper_rgb(str(wp), "bottom", 0.08)
            l_bg, p10, p90 = pc.compute_band_luminance_from_rgb_bytes(rgb)
            dec = pc.evaluate_contrast(
                l_bg, p10, p90,
                prev_mode=None, preset="easy-read", desktop="cosmic",
                edge="bottom", band_pct=0.08, target_cr=7.0,
                wallpaper_path=str(wp), wallpaper_hash="h2",
            )
            self.assertEqual(dec.mode, "light-bg")
            self.assertEqual(dec.fg_hex, "#1F242B")
            self.assertEqual(dec.icon_variant, "charcoal")
            self.assertGreaterEqual(dec.contrast_ratio, 7.0)
            self.assertFalse(dec.scrim_required)

    def test_bundled_wallpapers_pass_readability(self):
        """Verify real repository wallpapers achieve >= target contrast."""
        if BUNDLED_SUNSET_WP.is_file():
            rgb = pc.sample_wallpaper_rgb(str(BUNDLED_SUNSET_WP), "left", 0.06)
            l_bg, p10, p90 = pc.compute_band_luminance_from_rgb_bytes(rgb)
            dec = pc.evaluate_contrast(
                l_bg, p10, p90,
                prev_mode=None, preset="ember", desktop="cosmic",
                edge="left", band_pct=0.06, target_cr=4.5,
                wallpaper_path=str(BUNDLED_SUNSET_WP), wallpaper_hash="sun",
            )
            self.assertEqual(dec.mode, "dark-bg")
            self.assertEqual(dec.fg_hex, "#F8FAFC")
            self.assertEqual(dec.icon_variant, "white")
            self.assertGreaterEqual(dec.effective_cr, 7.0)

        if BUNDLED_DAY_WP.is_file():
            rgb = pc.sample_wallpaper_rgb(str(BUNDLED_DAY_WP), "bottom", 0.08)
            l_bg, p10, p90 = pc.compute_band_luminance_from_rgb_bytes(rgb)
            dec = pc.evaluate_contrast(
                l_bg, p10, p90,
                prev_mode=None, preset="easy-read", desktop="cosmic",
                edge="bottom", band_pct=0.08, target_cr=7.0,
                wallpaper_path=str(BUNDLED_DAY_WP), wallpaper_hash="day",
            )
            self.assertEqual(dec.mode, "light-bg")
            self.assertEqual(dec.fg_hex, "#1F242B")
            self.assertEqual(dec.icon_variant, "charcoal")
            self.assertGreaterEqual(dec.effective_cr, 7.0)
            self.assertGreaterEqual(dec.effective_worst_cr, 4.5)

    def test_midtone_and_split_photo_triggers_scrim_fallback(self):
        """QA #3: Mid-tone and bright-horizon/dark-forest photos trigger scrim fallback."""
        with tempfile.TemporaryDirectory() as tmp:
            # 1. Split high-contrast photo (bright sky + dark forest)
            split_wp = make_split_horizon_image(Path(tmp) / "split.png")
            rgb = pc.sample_wallpaper_rgb(str(split_wp), "bottom", 0.08)
            l_bg, p10, p90 = pc.compute_band_luminance_from_rgb_bytes(rgb)
            dec_aa = pc.evaluate_contrast(
                l_bg, p10, p90,
                prev_mode=None, preset="breeze", desktop="cosmic",
                edge="bottom", band_pct=0.08, target_cr=4.5,
                wallpaper_path=str(split_wp), wallpaper_hash="split",
            )
            self.assertTrue(dec_aa.scrim_required)
            self.assertGreaterEqual(dec_aa.effective_cr, 4.5)
            self.assertGreaterEqual(dec_aa.effective_worst_cr, 4.5)

            # 2. Uniform mid-tone gray right in the ambiguous zone (L ~ 0.21)
            mid_wp = make_solid_image(Path(tmp) / "mid.png", (126, 126, 126))
            rgb_mid = pc.sample_wallpaper_rgb(str(mid_wp), "bottom", 0.08)
            l_mid, p10_m, p90_m = pc.compute_band_luminance_from_rgb_bytes(rgb_mid)
            self.assertTrue(0.18 <= l_mid <= 0.24)
            dec_mid = pc.evaluate_contrast(
                l_mid, p10_m, p90_m,
                prev_mode=None, preset="easy-read", desktop="cosmic",
                edge="bottom", band_pct=0.08, target_cr=7.0,
                wallpaper_path=str(mid_wp), wallpaper_hash="mid",
            )
            self.assertTrue(dec_mid.scrim_required)
            self.assertGreaterEqual(dec_mid.effective_cr, 7.0)

    def test_hysteresis_band_holds_previous_state(self):
        """Hysteresis band [0.18, 0.24] keeps previous polarity to prevent flicker."""
        dec_from_dark = pc.evaluate_contrast(
            0.21, 0.20, 0.22,
            prev_mode="dark-bg", preset="breeze", desktop="cosmic",
            edge="bottom", band_pct=0.08, target_cr=4.5,
            wallpaper_path="/tmp/x", wallpaper_hash="h",
        )
        self.assertEqual(dec_from_dark.mode, "dark-bg")
        self.assertTrue(dec_from_dark.hysteresis_held)

        dec_from_light = pc.evaluate_contrast(
            0.21, 0.20, 0.22,
            prev_mode="light-bg", preset="breeze", desktop="cosmic",
            edge="bottom", band_pct=0.08, target_cr=4.5,
            wallpaper_path="/tmp/x", wallpaper_hash="h",
        )
        self.assertEqual(dec_from_light.mode, "light-bg")
        self.assertTrue(dec_from_light.hysteresis_held)

    def test_ron_and_gnome_uri_parsers(self):
        ron = '(\n    output: "all",\n    source: Path("/usr/share/backgrounds/poiema/poiema-day.png"),\n)'
        self.assertEqual(
            pc.parse_cosmic_background_ron(ron),
            "/usr/share/backgrounds/poiema/poiema-day.png",
        )
        self.assertEqual(
            pc.parse_gnome_uri("'file:///usr/share/backgrounds/My%20Dawn.jpg'\n"),
            "/usr/share/backgrounds/My Dawn.jpg",
        )

    def test_symbolic_svg_catalog_exists(self):
        for variant in ("charcoal", "white"):
            for name in (
                "poiema-launcher-symbolic.svg",
                "poiema-update-symbolic.svg",
                "system-shutdown-symbolic.svg",
            ):
                p = SYMBOLIC_DIR / variant / name
                self.assertTrue(p.is_file(), f"Missing symbolic asset: {p}")


class TestPoiemaContrastCLI(unittest.TestCase):
    def _env(self, root: Path) -> dict[str, str]:
        env = os.environ.copy()
        env["HOME"] = str(root)
        env["XDG_CONFIG_HOME"] = str(root / "config")
        env["XDG_CACHE_HOME"] = str(root / "cache")
        env["XDG_STATE_HOME"] = str(root / "state")
        env["XDG_DATA_HOME"] = str(root / "data")
        env["XDG_CURRENT_DESKTOP"] = "COSMIC"
        return env

    def test_dry_run_does_not_write_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            wp = make_solid_image(root / "dark.png", (12, 18, 28))
            res = subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--dry-run", "--json", "--preset", "easy-read", "--wallpaper", str(wp)],
                env=self._env(root), capture_output=True, text=True, check=True,
            )
            data = json.loads(res.stdout)
            self.assertEqual(data["mode"], "dark-bg")
            self.assertEqual(data["fg_hex"], "#F8FAFC")
            self.assertFalse((root / "cache" / "poiema" / "contrast.env").exists())

    def test_missing_and_corrupt_wallpaper_fallback(self):
        """QA #4: Missing/corrupt wallpaper logs warning and exits cleanly with fallback polarity."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            env = self._env(root)

            # Missing wallpaper under ember (fallback dark-bg)
            res_missing = subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--force", "--preset", "ember", "--wallpaper", str(root / "nope.png")],
                env=env, capture_output=True, text=True,
            )
            self.assertEqual(res_missing.returncode, 0)
            self.assertIn("WARNING", res_missing.stderr)
            cached = pc.read_env_file(str(root / "cache" / "poiema" / "contrast.env"))
            self.assertEqual(cached["POIEMA_CONTRAST_MODE"], "dark-bg")
            self.assertEqual(cached["POIEMA_USED_FALLBACK"], "true")

            # Corrupt wallpaper under easy-read (fallback light-bg)
            corrupt = root / "corrupt.png"
            corrupt.write_bytes(b"not-a-valid-image-at-all")
            res_corrupt = subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--force", "--preset", "easy-read", "--wallpaper", str(corrupt)],
                env=env, capture_output=True, text=True,
            )
            self.assertEqual(res_corrupt.returncode, 0)
            self.assertIn("WARNING", res_corrupt.stderr)
            cached2 = pc.read_env_file(str(root / "cache" / "poiema" / "contrast.env"))
            self.assertEqual(cached2["POIEMA_CONTRAST_MODE"], "light-bg")
            self.assertEqual(cached2["POIEMA_USED_FALLBACK"], "true")

    def test_cache_hit_force_and_undo(self):
        """Verify hash cache skip, --force recomputation, COSMIC opacity guardrail, and --undo."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            env = self._env(root)

            # Set up a mock COSMIC panel opacity file
            panel_v1 = root / "config" / "cosmic" / "com.system76.CosmicPanel.Panel" / "v1"
            panel_v1.mkdir(parents=True)
            opacity_file = panel_v1 / "opacity"
            opacity_file.write_text("0.85\n", encoding="utf-8")

            dark_wp = make_solid_image(root / "dark.png", (16, 20, 30))
            split_wp = make_split_horizon_image(root / "split.png")

            # Run 1: dark wallpaper on breeze (no scrim needed, opacity stays 0.85)
            subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--preset", "breeze", "--wallpaper", str(dark_wp)],
                env=env, check=True,
            )
            env_file = root / "cache" / "poiema" / "contrast.env"
            mtime1 = env_file.stat().st_mtime_ns
            self.assertEqual(opacity_file.read_text(encoding="utf-8").strip(), "0.85")

            # Run 2: same wallpaper without --force -> hash cache hit (file untouched)
            time.sleep(0.02)
            subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--preset", "breeze", "--wallpaper", str(dark_wp)],
                env=env, check=True,
            )
            self.assertEqual(env_file.stat().st_mtime_ns, mtime1)

            # Run 3: split wallpaper -> scrim guardrail raises panel opacity >= 0.92
            subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--preset", "breeze", "--wallpaper", str(split_wp)],
                env=env, check=True,
            )
            cached = pc.read_env_file(str(env_file))
            self.assertEqual(cached["POIEMA_SCRIM_REQUIRED"], "true")
            self.assertGreaterEqual(float(opacity_file.read_text(encoding="utf-8").strip()), 0.92)
            # GNOME companion stylesheet also generated
            gnome_css = (root / "cache" / "poiema" / "gnome-shell-contrast.css").read_text(encoding="utf-8")
            self.assertIn("#panel", gnome_css)

            # Run 4: --undo restores previous contrast state AND 0.85 panel opacity
            subprocess.run(
                [sys.executable, str(CONTRAST_BIN), "--undo"],
                env=env, check=True, stdout=subprocess.DEVNULL,
            )
            restored = pc.read_env_file(str(env_file))
            self.assertEqual(restored["POIEMA_CONTRAST_MODE"], "dark-bg")
            self.assertEqual(opacity_file.read_text(encoding="utf-8").strip(), "0.85")

    def test_apply_theme_hook_runs_poiema_contrast(self):
        """End-to-end test: poiema-apply-theme switches preset and updates contrast.env."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            env = self._env(root)
            env["POIEMA_THEMES_DIR"] = str(THEMES_DIR)
            env["POIEMA_CONTRAST_BIN"] = str(CONTRAST_BIN)

            subprocess.run(
                ["bash", str(APPLY_THEME_BIN), "ember"],
                env=env, check=True, capture_output=True, text=True,
            )
            env_file = root / "cache" / "poiema" / "contrast.env"
            self.assertTrue(env_file.is_file())
            cached = pc.read_env_file(str(env_file))
            self.assertEqual(cached["POIEMA_PRESET"], "ember")
            self.assertEqual(cached["POIEMA_CONTRAST_MODE"], "dark-bg")

    def test_performance_under_150ms(self):
        """QA #5: Cold run executes in < 150 ms on real bundled 2720x1530 wallpaper."""
        if not BUNDLED_DAY_WP.is_file():
            self.skipTest("Bundled wallpaper not present")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            env = self._env(root)
            # Measure median of 5 runs (avoid single noisy OS scheduling jitter)
            samples_ms = []
            for _ in range(5):
                t0 = time.perf_counter()
                subprocess.run(
                    [
                        sys.executable, str(CONTRAST_BIN),
                        "--force", "--preset", "easy-read",
                        "--wallpaper", str(BUNDLED_DAY_WP),
                    ],
                    env=env, check=True, stdout=subprocess.DEVNULL,
                )
                samples_ms.append((time.perf_counter() - t0) * 1000.0)
            samples_ms.sort()
            median_ms = samples_ms[len(samples_ms) // 2]
            self.assertLess(
                median_ms, 150.0,
                f"Expected median execution < 150 ms, got {median_ms:.1f} ms (all: {samples_ms})",
            )


if __name__ == "__main__":
    unittest.main(verbosity=2)
