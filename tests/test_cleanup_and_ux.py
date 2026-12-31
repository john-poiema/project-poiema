#!/usr/bin/env python3
"""Regression tests for fresh-install Easy Read autostart, repo cleanup, and weather privacy/town picker."""

from __future__ import annotations

import ast
import configparser
import json
import os
import py_compile
import tempfile
import tomllib
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CONTAINERFILE = REPO_ROOT / "Containerfile"
REBRAND_SH = REPO_ROOT / "build_files" / "rebrand.sh"
EASY_BAR = REPO_ROOT / "files" / "usr" / "bin" / "poiema-easy-bar"
EASY_BAR_SKEL_AUTOSTART = (
    REPO_ROOT / "files" / "etc" / "skel" / ".config" / "autostart" / "poiema-easy-bar.desktop"
)
DISK_CONFIG_DIR = REPO_ROOT / "disk_config"
ISO_TOML = DISK_CONFIG_DIR / "iso.toml"
VERIFY_IMAGE = REPO_ROOT / "tests" / "verify-image.sh"


def _extract_pure_weather_helpers():
    """Load load_weather_config and save_weather_config from poiema-easy-bar without GTK."""
    source = EASY_BAR.read_text(encoding="utf-8")
    tree = ast.parse(source, filename=str(EASY_BAR))
    wanted = {"load_weather_config", "save_weather_config"}
    funcs = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name in wanted]
    module_ast = ast.Module(body=funcs, type_ignores=[])
    ast.fix_missing_locations(module_ast)
    ns = {"os": os, "json": json, "WEATHER_CONFIG_PATH": "/tmp/unused-weather.json"}
    exec(compile(module_ast, str(EASY_BAR), "exec"), ns)
    return ns["load_weather_config"], ns["save_weather_config"]


class TestFreshInstallAndCleanup(unittest.TestCase):
    def test_easy_read_bar_autostarts_on_fresh_install(self):
        self.assertTrue(EASY_BAR_SKEL_AUTOSTART.is_file())
        parser = configparser.ConfigParser(interpolation=None)
        parser.read(EASY_BAR_SKEL_AUTOSTART, encoding="utf-8")
        self.assertEqual(parser.get("Desktop Entry", "Exec"), "/usr/bin/poiema-easy-bar")
        self.assertEqual(parser.get("Desktop Entry", "X-GNOME-Autostart-enabled"), "true")

        cf = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn(
            "COPY files/etc/skel/.config/autostart/poiema-easy-bar.desktop /etc/skel/.config/autostart/poiema-easy-bar.desktop",
            cf,
        )
        self.assertIn("/etc/skel/.config/autostart/poiema-easy-bar.desktop", VERIFY_IMAGE.read_text(encoding="utf-8"))

    def test_stray_readme_copy_deleted(self):
        self.assertFalse((REPO_ROOT / "1nF8Aq_NMtssPDXDvctn-8ja4VUcLJFCe").exists())

    def test_rebrand_urls_updated_from_alpha1(self):
        text = REBRAND_SH.read_text(encoding="utf-8")
        self.assertNotIn("project-poiema-alpha1", text)
        self.assertIn('HOME_URL="https://github.com/john-poiema/project-poiema"', text)
        self.assertIn('SUPPORT_URL="https://github.com/john-poiema/project-poiema/issues"', text)
        self.assertIn('BUG_REPORT_URL="https://github.com/john-poiema/project-poiema/issues"', text)
        self.assertIn('VENDOR_URL="https://github.com/john-poiema/project-poiema"', text)
        self.assertIn('CPE_NAME="cpe:/o:projectpoiema:poiema:45"', text)

    def test_disk_config_iso_toml_replaces_stale_ublue_templates(self):
        self.assertFalse((DISK_CONFIG_DIR / "iso-gnome.toml").exists())
        self.assertFalse((DISK_CONFIG_DIR / "iso-kde.toml").exists())
        self.assertTrue(ISO_TOML.is_file())

        parsed = tomllib.loads(ISO_TOML.read_text(encoding="utf-8"))
        ks_contents = parsed["customizations"]["installer"]["kickstart"]["contents"]
        self.assertNotIn("ublue-os/image-template", ks_contents)
        self.assertIn("ghcr.io/john-poiema/project-poiema:latest", ks_contents)
        self.assertIn("--enforce-container-sigpolicy", ks_contents)

        enabled_modules = parsed["customizations"]["installer"]["modules"]["enable"]
        self.assertIn("org.fedoraproject.Anaconda.Modules.Users", enabled_modules)
        self.assertIn("org.fedoraproject.Anaconda.Modules.Network", enabled_modules)

    def test_easy_bar_weather_discloses_ipwho_and_supports_manual_town(self):
        py_compile.compile(str(EASY_BAR), doraise=True)
        text = EASY_BAR.read_text(encoding="utf-8")
        self.assertIn("ipwho.is", text)
        self.assertIn("Enter your town", text)
        self.assertIn("geocoding-api.open-meteo.com", text)

        load_cfg, save_cfg = _extract_pure_weather_helpers()
        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = os.path.join(tmp, "poiema", "weather.json")
            self.assertEqual(load_cfg(cfg_path), {"mode": "auto"})

            manual = {
                "mode": "manual",
                "city": "Austin, Texas",
                "latitude": 30.2672,
                "longitude": -97.7431,
            }
            save_cfg(manual, cfg_path)
            loaded = load_cfg(cfg_path)
            self.assertEqual(loaded, manual)

            save_cfg({"mode": "auto"}, cfg_path)
            self.assertEqual(load_cfg(cfg_path), {"mode": "auto"})

    def test_easy_bar_handles_missing_desktop_entries_and_aliases(self):
        source = EASY_BAR.read_text(encoding="utf-8")
        self.assertIn("mode=ctypes.RTLD_GLOBAL", source)
        self.assertIn("KeyboardMode.ON_DEMAND", source)

        tree = ast.parse(source, filename=str(EASY_BAR))
        wanted_funcs = {"desktop_id_candidates", "resolve_desktop_app_info"}
        wanted_assigns = {"DESKTOP_ID_ALIASES"}
        body = []
        for node in tree.body:
            if isinstance(node, ast.FunctionDef) and node.name in wanted_funcs:
                body.append(node)
            elif isinstance(node, ast.Assign):
                if any(isinstance(t, ast.Name) and t.id in wanted_assigns for t in node.targets):
                    body.append(node)
        module_ast = ast.Module(body=body, type_ignores=[])
        ast.fix_missing_locations(module_ast)

        class DummyGLibError(Exception):
            pass

        class DummyGLib:
            Error = DummyGLibError

        ns = {"GLib": DummyGLib}
        exec(compile(module_ast, str(EASY_BAR), "exec"), ns)
        resolve = ns["resolve_desktop_app_info"]

        def fake_pygobject_358_loader(desktop_id):
            if desktop_id == "org.mozilla.firefox.desktop":
                return {"desktop_id": desktop_id}
            raise TypeError("constructor returned NULL")

        # Must not raise on missing desktop IDs (e.g. uninstalled Chrome)
        self.assertIsNone(resolve("com.google.Chrome", loader=fake_pygobject_358_loader))
        # Must transparently resolve legacy "firefox" to Fedora 45's org.mozilla.firefox.desktop
        self.assertEqual(
            resolve("firefox", loader=fake_pygobject_358_loader),
            {"desktop_id": "org.mozilla.firefox.desktop"},
        )

    def test_cosmic_1_12_wallpaper_configs_point_to_real_files(self):
        real_day = "/usr/share/backgrounds/poiema/8cec96f2.jpeg"
        real_dark = "/usr/share/backgrounds/poiema/9e0da3dc.jpeg"

        skel_cosmic = REPO_ROOT / "files" / "etc" / "skel" / ".config" / "cosmic"
        for rel, expected_wp in (
            ("com.system76.CosmicBackground/v1/all", real_day),
            ("com.system76.CosmicBackground.Light/v1/all", real_day),
            ("com.system76.CosmicBackground.Dark/v1/all", real_dark),
        ):
            cfg = skel_cosmic / rel
            self.assertTrue(cfg.is_file(), f"Missing skel wallpaper config: {cfg}")
            text = cfg.read_text(encoding="utf-8")
            self.assertIn(expected_wp, text)
            self.assertNotIn("poiema-day.png", text)
            self.assertNotIn("poiema-sunset.png", text)
            same_on_all = cfg.parent / "same-on-all"
            self.assertTrue(same_on_all.is_file())
            self.assertEqual(same_on_all.read_text(encoding="utf-8").strip(), "true")

        themes_root = REPO_ROOT / "files" / "usr" / "share" / "poiema" / "themes"
        for preset, expected_wp in (
            ("easy-read", real_day),
            ("breeze", real_day),
            ("horizon", real_day),
            ("ember", real_dark),
        ):
            cfg = themes_root / preset / "com.system76.CosmicBackground" / "v1" / "all"
            text = cfg.read_text(encoding="utf-8")
            self.assertIn(expected_wp, text)
            self.assertNotIn("poiema-day.png", text)
            self.assertNotIn("poiema-sunset.png", text)

        apply_theme = (REPO_ROOT / "files" / "usr" / "bin" / "poiema-apply-theme").read_text(encoding="utf-8")
        self.assertIn("com.system76.CosmicBackground.${BG_MODE}/v1", apply_theme)

        path_unit = (
            REPO_ROOT / "files" / "usr" / "lib" / "systemd" / "user" / "poiema-contrast-wallpaper.path"
        ).read_text(encoding="utf-8")
        self.assertIn("com.system76.CosmicBackground.Light/v1/all", path_unit)
        self.assertIn("com.system76.CosmicBackground.Dark/v1/all", path_unit)

        build_sh = (REPO_ROOT / "build_files" / "build.sh").read_text(encoding="utf-8")
        self.assertIn("com.system76.CosmicBackground.Light", build_sh)
        self.assertIn("com.system76.CosmicBackground.Dark", build_sh)
        self.assertIn("rm -rf /usr/share/backgrounds/cosmic/*", build_sh)

        wp_dir = REPO_ROOT / "system_files" / "usr" / "share" / "backgrounds" / "poiema"
        for fname in (
            "8cec96f2.jpeg",
            "9e0da3dc.jpeg",
            "poiema-silk-light.jpg",
            "poiema-silk-dark.jpg",
            "poiema-dawn-light.jpg",
            "poiema-dusk-dark.jpg",
        ):
            self.assertTrue((wp_dir / fname).is_file(), f"Missing Poiema wallpaper: {fname}")
            self.assertIn(fname, build_sh)

    def test_themed_cosmic_apps_settings_folder_and_bg_reload(self):
        icons_root = REPO_ROOT / "files" / "usr" / "share" / "icons" / "hicolor"
        for icon_name in (
            "poiema-files",
            "poiema-settings",
            "poiema-terminal",
            "poiema-text-editor",
            "poiema-player",
            "poiema-app-store",
            "poiema-app-hub",
            "poiema-layout-picker",
        ):
            for sz in (64, 128, 256, 512):
                png = icons_root / f"{sz}x{sz}" / "apps" / f"{icon_name}.png"
                self.assertTrue(png.is_file(), f"Missing icon PNG: {png}")
                self.assertEqual(png.read_bytes()[:8], b"\x89PNG\r\n\x1a\n")

        self.assertTrue((icons_root / "scalable" / "apps" / "poiema-screenshot.svg").is_file())

        build_sh = (REPO_ROOT / "build_files" / "build.sh").read_text(encoding="utf-8")
        for mapping in (
            "com.system76.CosmicFiles.desktop:poiema-files",
            "com.system76.CosmicSettings.desktop:poiema-settings",
            "com.system76.CosmicTerm.desktop:poiema-terminal",
            "com.system76.CosmicEdit.desktop:poiema-text-editor",
            "com.system76.CosmicPlayer.desktop:poiema-player",
            "com.system76.CosmicScreenshot.desktop:poiema-screenshot",
            "com.system76.CosmicStore.desktop:poiema-app-store",
        ):
            self.assertIn(mapping, build_sh)

        # Settings moved into COSMIC App Library's System folder & removed from pinned favorites
        self.assertIn("Categories=COSMIC;System;Settings;", build_sh)
        skel_favs = (
            REPO_ROOT / "files" / "etc" / "skel" / ".config" / "cosmic" / "com.system76.CosmicAppList" / "v1" / "favorites"
        ).read_text(encoding="utf-8")
        self.assertNotIn("com.system76.CosmicSettings", skel_favs)
        live_sh = (REPO_ROOT / "iso" / "build-live.sh").read_text(encoding="utf-8")
        self.assertNotIn('"com.system76.CosmicSettings"', live_sh)

        # Wallpaper redraw workaround: poiema-contrast & poiema-apply-theme reload cosmic-bg
        contrast_py = (REPO_ROOT / "files" / "usr" / "bin" / "poiema-contrast").read_text(encoding="utf-8")
        self.assertIn("def reload_cosmic_bg()", contrast_py)
        self.assertIn("reload_cosmic_bg()", contrast_py)
        apply_theme = (REPO_ROOT / "files" / "usr" / "bin" / "poiema-apply-theme").read_text(encoding="utf-8")
        self.assertIn("pkill -x cosmic-bg", apply_theme)

        # Power symbolic SVGs use filled geometry (no stroke) for GTK 4.24
        for variant in ("charcoal", "white"):
            svg = (
                REPO_ROOT / "files" / "usr" / "share" / "icons" / "poiema" / "symbolic" / variant / "system-shutdown-symbolic.svg"
            ).read_text(encoding="utf-8")
            self.assertNotIn("stroke=", svg)
            self.assertIn("fill=", svg)


if __name__ == "__main__":
    unittest.main()
