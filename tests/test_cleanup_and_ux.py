#!/usr/bin/env python3
"""Regression tests for fresh-install Easy Read autostart, repo cleanup, and weather privacy/town picker."""

from __future__ import annotations

import ast
import configparser
import json
import os
import py_compile
import subprocess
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
        for desktop_file, icon_name, display_name in (
            ("com.system76.CosmicFiles.desktop", "poiema-files", "Poiema Files"),
            ("com.system76.CosmicSettings.desktop", "poiema-settings", "Poiema Settings"),
            ("com.system76.CosmicTerm.desktop", "poiema-terminal", "Poiema Terminal"),
            ("com.system76.CosmicEdit.desktop", "poiema-text-editor", "Poiema Text Editor"),
            ("com.system76.CosmicPlayer.desktop", "poiema-player", "Poiema Media Player"),
            ("com.system76.CosmicScreenshot.desktop", "poiema-screenshot", "Poiema Screenshot"),
            ("com.system76.CosmicStore.desktop", "poiema-app-store", "Poiema App Store"),
            ("com.system76.CosmicAppLibrary.desktop", "poiema-launcher", "Poiema Apps"),
        ):
            self.assertIn(desktop_file, build_sh)
            self.assertIn(icon_name, build_sh)
            self.assertIn(display_name, build_sh)

        # Settings moved into COSMIC App Library's System folder; Settings, Files, and legacy App Hub removed from taskbar favorites
        self.assertIn("Categories=COSMIC;System;Settings;", build_sh)
        skel_favs = (
            REPO_ROOT / "files" / "etc" / "skel" / ".config" / "cosmic" / "com.system76.CosmicAppList" / "v1" / "favorites"
        ).read_text(encoding="utf-8")
        self.assertIn('"poiema-home"', skel_favs)
        self.assertNotIn("com.system76.CosmicSettings", skel_favs)
        self.assertNotIn("com.system76.CosmicFiles", skel_favs)
        self.assertNotIn("poiema-app-hub", skel_favs)

        live_sh = (REPO_ROOT / "iso" / "build-live.sh").read_text(encoding="utf-8")
        self.assertIn('"poiema-home"', live_sh)
        self.assertNotIn('"com.system76.CosmicSettings"', live_sh)
        self.assertNotIn('"com.system76.CosmicFiles"', live_sh)
        self.assertNotIn('"poiema-app-hub"', live_sh)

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

    def test_cosmic_desktop_rebrand_preserves_actions_and_categories(self):
        build_sh = (REPO_ROOT / "build_files" / "build.sh").read_text(encoding="utf-8")
        start = build_sh.index("python3 - <<'PYEOF'\n") + len("python3 - <<'PYEOF'\n")
        end = build_sh.index("\nPYEOF", start)
        py_block = build_sh[start:end]
        # Strip the runtime glob loop at the bottom so we can unit-test CORE_APPS and rewrite_desktop_entry
        loop_marker = "for path in sorted(glob.glob("
        helper_src = py_block[: py_block.index(loop_marker)]
        ns: dict = {}
        exec(compile(helper_src, "build_files/build.sh", "exec"), ns)
        rewrite = ns["rewrite_desktop_entry"]
        core_apps = ns["CORE_APPS"]

        with tempfile.TemporaryDirectory() as tmp:
            store = Path(tmp) / "com.system76.CosmicStore.desktop"
            store.write_text(
                "[Desktop Entry]\n"
                "Type=Application\n"
                "Name=COSMIC Store\n"
                "Name[en_US]=COSMIC Store\n"
                "GenericName=Software Center\n"
                "Comment=Install apps on COSMIC\n"
                "Icon=com.system76.CosmicStore\n"
                "Categories=COSMIC;System;\n"
                "\n"
                "[Desktop Action new-window]\n"
                "Name=New Window\n"
                "Exec=cosmic-store\n",
                encoding="utf-8",
            )
            rewrite(str(store), core_apps["com.system76.CosmicStore.desktop"])
            updated = store.read_text(encoding="utf-8")
            self.assertIn("Icon=poiema-app-store\n", updated)
            self.assertIn("Name=Poiema App Store\n", updated)
            self.assertIn("Name[en_US]=Poiema App Store\n", updated)
            self.assertIn("GenericName=Full App Store\n", updated)
            self.assertIn("Comment=Browse and install all Flatpak and Linux applications\n", updated)
            self.assertIn("Categories=COSMIC;System;\n", updated)
            self.assertIn("[Desktop Action new-window]\nName=New Window\n", updated)

            fallback = Path(tmp) / "com.system76.CosmicMonitor.desktop"
            fallback.write_text(
                "[Desktop Entry]\n"
                "Name=COSMIC Monitor\n"
                "GenericName=COSMIC System Monitor\n"
                "Comment=Inspect COSMIC processes\n"
                "OnlyShowIn=COSMIC;\n",
                encoding="utf-8",
            )
            rewrite(str(fallback), core_apps.get(fallback.name))
            fb_updated = fallback.read_text(encoding="utf-8")
            self.assertIn("Name=Poiema Monitor\n", fb_updated)
            self.assertIn("GenericName=Poiema System Monitor\n", fb_updated)
            self.assertIn("Comment=Inspect Poiema processes\n", fb_updated)
            self.assertIn("OnlyShowIn=COSMIC;\n", fb_updated)

    def test_merged_poiema_home_packaging_and_desktop_files(self):
        # Legacy Python poiema-home script retired in favor of the unified Rust binary
        self.assertFalse((REPO_ROOT / "files" / "usr" / "bin" / "poiema-home").exists())

        cf = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn(
            "COPY --from=app-hub-builder /src/poiema-app-hub/target/release/poiema-app-hub /usr/libexec/poiema-home",
            cf,
        )
        self.assertIn("libgtk4-layer-shell.so.0", cf)
        self.assertIn("LD_PRELOAD=", cf)
        self.assertIn("exec /usr/libexec/poiema-home", cf)
        self.assertNotIn("COPY files/usr/bin/poiema-home /usr/bin/poiema-home", cf)
        self.assertIn("exec /usr/bin/poiema-home --tab=get-apps", cf)

        home_desktop = configparser.ConfigParser(interpolation=None)
        home_desktop.read(REPO_ROOT / "files" / "usr" / "share" / "applications" / "poiema-home.desktop", encoding="utf-8")
        self.assertEqual(home_desktop.get("Desktop Entry", "Exec"), "/usr/bin/poiema-home")
        self.assertEqual(home_desktop.get("Desktop Entry", "Icon"), "poiema-home")
        self.assertEqual(home_desktop.get("Desktop Entry", "StartupWMClass"), "org.projectpoiema.Home")

        hub_desktop = configparser.ConfigParser(interpolation=None)
        hub_desktop.read(REPO_ROOT / "files" / "usr" / "share" / "applications" / "poiema-app-hub.desktop", encoding="utf-8")
        self.assertEqual(hub_desktop.get("Desktop Entry", "NoDisplay"), "true")
        self.assertEqual(hub_desktop.get("Desktop Entry", "Exec"), "/usr/bin/poiema-home --tab=get-apps")
        self.assertEqual(hub_desktop.get("Desktop Entry", "StartupWMClass"), "org.projectpoiema.Home")

        welcome_py = REPO_ROOT / "files" / "usr" / "bin" / "poiema-welcome"
        py_compile.compile(str(welcome_py), doraise=True)
        self.assertIn('["poiema-home", "--tab=get-apps"]', welcome_py.read_text(encoding="utf-8"))

        easy_bar_text = EASY_BAR.read_text(encoding="utf-8")
        py_compile.compile(str(EASY_BAR), doraise=True)
        self.assertIn("def _prune_retired_favorites", easy_bar_text)
        self.assertIn("app_info.should_show()", easy_bar_text)
        self.assertNotIn("cosmic-app-library", easy_bar_text)
        self.assertIn('launch_cmd(["poiema-home"])', easy_bar_text)

        # Breeze, Ember, and Horizon no longer duplicate Apps next to Poiema Home
        for rel in (
            "breeze/com.system76.CosmicPanel.Panel/v1/plugins_center",
            "ember/com.system76.CosmicPanel.Dock/v1/plugins_center",
            "horizon/com.system76.CosmicPanel.Dock/v1/plugins_center",
        ):
            text = (REPO_ROOT / "files" / "usr" / "share" / "poiema" / "themes" / rel).read_text(encoding="utf-8")
            self.assertNotIn("CosmicPanelAppButton", text)

        # Poiema Home must scrub libgtk4-layer-shell from LD_PRELOAD at the start of main()
        # so launched child apps do not inherit it
        main_rs = (REPO_ROOT / "src" / "poiema-app-hub" / "src" / "main.rs").read_text(encoding="utf-8")
        self.assertIn("fn scrub_layer_shell_preload()", main_rs)
        self.assertIn("scrub_layer_shell_preload();", main_rs)
        self.assertIn("remove_var(\"LD_PRELOAD\")", main_rs)

    def test_stage_only_auto_updates_and_gentle_notifier(self):
        dropin = (
            REPO_ROOT
            / "files"
            / "usr"
            / "lib"
            / "systemd"
            / "system"
            / "bootc-fetch-apply-updates.service.d"
            / "10-poiema-stage-only.conf"
        )
        self.assertTrue(dropin.is_file(), "Stage-only bootc update drop-in must exist")
        dropin_text = dropin.read_text(encoding="utf-8")
        self.assertIn("ExecStart=\n", dropin_text)
        self.assertIn("ExecStart=/usr/bin/bootc upgrade --quiet", dropin_text)
        self.assertNotIn("--apply", dropin_text, "Auto-updates must stage quietly, never force-reboot")

        cf = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn("10-poiema-stage-only.conf", cf)
        self.assertIn("systemctl enable bootc-fetch-apply-updates.timer", cf)
        self.assertIn("systemctl --global enable poiema-update-notify.timer", cf)

        notifier = REPO_ROOT / "files" / "usr" / "bin" / "poiema-update-notify"
        syntax = subprocess.run(["bash", "-n", str(notifier)], capture_output=True, text=True, check=False)
        self.assertEqual(syntax.returncode, 0, f"Syntax error in poiema-update-notify: {syntax.stderr}")
        notifier_text = notifier.read_text(encoding="utf-8")
        self.assertIn("bootc status --json", notifier_text)
        self.assertIn("rpm-ostree status --json", notifier_text)

    def test_easy_bar_windows_button_and_fallbacks(self):
        py_compile.compile(str(EASY_BAR), doraise=True)
        source = EASY_BAR.read_text(encoding="utf-8")

        # Button sits on the far right (after Clock) and updates contrast icon.
        clock_pos = source.index("right.append(self._build_clock_menu())")
        win_pos = source.index("right.append(windows_btn)")
        self.assertGreater(win_pos, clock_pos)
        self.assertIn('"Windows"', source)
        self.assertIn('Gtk.Image.new_from_icon_name("poiema-windows")', source)
        self.assertIn('Gtk.Image.new_from_icon_name("poiema-power")', source)
        for icon_name in ("poiema-windows", "poiema-power"):
            for size in ("64x64", "128x128", "256x256", "512x512"):
                icon_file = REPO_ROOT / "files" / "usr" / "share" / "icons" / "hicolor" / size / "apps" / f"{icon_name}.png"
                self.assertTrue(icon_file.is_file(), f"Missing {icon_file}")

        # Load open_windows_overview without GTK and exercise D-Bus + fallbacks.
        tree = ast.parse(source, filename=str(EASY_BAR))
        func_node = next(
            n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "open_windows_overview"
        )
        calls = []

        class _FakeError(Exception):
            pass

        class _FakeGLib:
            Error = _FakeError

        class _FakeBusType:
            SESSION = "session"

        class _FakeDBusCallFlags:
            NONE = 0

        class _FakeBus:
            def __init__(self, should_fail=False):
                self.should_fail = should_fail

            def call_sync(self, bus_name, obj_path, iface, method, *_rest):
                calls.append(("dbus", bus_name, obj_path, iface, method))
                if self.should_fail:
                    raise _FakeError("not running")

        class _FakeGio:
            BusType = _FakeBusType
            DBusCallFlags = _FakeDBusCallFlags

            def __init__(self, should_fail=False):
                self._bus = _FakeBus(should_fail=should_fail)

            def bus_get_sync(self, *_args):
                return self._bus

        launched = []

        class _FakeShutil:
            def __init__(self, available):
                self._available = set(available)

            def which(self, name):
                return f"/usr/bin/{name}" if name in self._available else None

        import io
        import types

        mod_ast = ast.Module(body=[func_node], type_ignores=[])
        ns = {
            "Gio": _FakeGio(should_fail=False),
            "GLib": _FakeGLib,
            "shutil": _FakeShutil([]),
            "launch_cmd": lambda cmd: launched.append(cmd),
            "sys": types.SimpleNamespace(stderr=io.StringIO()),
        }
        exec(compile(mod_ast, str(EASY_BAR), "exec"), ns)

        self.assertTrue(ns["open_windows_overview"]())
        self.assertEqual(
            calls,
            [("dbus", "com.system76.CosmicWorkspaces", "/com/system76/CosmicWorkspaces",
              "com.system76.CosmicWorkspaces", "Show")],
        )
        self.assertEqual(launched, [])

        # Falls back to cosmic-workspaces when D-Bus fails.
        ns["Gio"] = _FakeGio(should_fail=True)
        ns["shutil"] = _FakeShutil(["cosmic-workspaces", "cosmic-launcher"])
        self.assertTrue(ns["open_windows_overview"]())
        self.assertEqual(launched, [["cosmic-workspaces"]])

        # Falls back to cosmic-launcher alt-tab when cosmic-workspaces binary is absent.
        launched.clear()
        ns["shutil"] = _FakeShutil(["cosmic-launcher"])
        self.assertTrue(ns["open_windows_overview"]())
        self.assertEqual(launched, [["cosmic-launcher", "alt-tab"]])

        # Returns False gracefully when nothing is available.
        launched.clear()
        ns["shutil"] = _FakeShutil([])
        self.assertFalse(ns["open_windows_overview"]())
        self.assertEqual(launched, [])

    def test_breeze_shares_poiema_weather_pill_and_drops_terra_applet(self):
        breeze_wings = (
            REPO_ROOT
            / "files/usr/share/poiema/themes/breeze/com.system76.CosmicPanel.Panel/v1/plugins_wings"
        ).read_text(encoding="utf-8")
        self.assertNotIn("io.github.cosmic_utils.weather-applet", breeze_wings)

        containerfile = (REPO_ROOT / "Containerfile").read_text(encoding="utf-8")
        self.assertNotIn("cosmic-ext-applet-weather", containerfile)

        easy_bar = (REPO_ROOT / "files/usr/bin/poiema-easy-bar").read_text(encoding="utf-8")
        self.assertIn("--weather-only", easy_bar)
        self.assertIn("org.poiema.WeatherPill", easy_bar)
        self.assertIn("def _build_weather_menu(self, compact=False):", easy_bar)

        apply_theme = (REPO_ROOT / "files/usr/bin/poiema-apply-theme").read_text(encoding="utf-8")
        self.assertIn("poiema-weather-pill.desktop", apply_theme)
        self.assertIn("Exec=/usr/bin/poiema-easy-bar --weather-only", apply_theme)

        apply_bin = REPO_ROOT / "files/usr/bin/poiema-apply-theme"
        themes_dir = REPO_ROOT / "files/usr/share/poiema/themes"
        with tempfile.TemporaryDirectory() as tmp:
            cfg = os.path.join(tmp, "config")
            data = os.path.join(tmp, "data")
            env = os.environ.copy()
            env.update(
                {
                    "HOME": tmp,
                    "XDG_CONFIG_HOME": cfg,
                    "XDG_DATA_HOME": data,
                    "POIEMA_THEMES_DIR": str(themes_dir),
                    "POIEMA_CONTRAST_BIN": "/bin/false",
                }
            )
            easy_auto = os.path.join(cfg, "autostart", "poiema-easy-bar.desktop")
            weather_auto = os.path.join(cfg, "autostart", "poiema-weather-pill.desktop")

            for preset, expect_easy, expect_weather in (
                ("easy-read", True, False),
                ("breeze", False, True),
                ("horizon", False, False),
                ("ember", False, False),
            ):
                res = subprocess.run(
                    [str(apply_bin), preset], env=env, capture_output=True, text=True
                )
                self.assertEqual(res.returncode, 0, f"{preset} failed: {res.stderr}")
                self.assertEqual(os.path.isfile(easy_auto), expect_easy, preset)
                self.assertEqual(os.path.isfile(weather_auto), expect_weather, preset)

    def test_calendar_event_helpers_and_all_layout_continuity(self):
        src_path = REPO_ROOT / "files/usr/bin/poiema-easy-bar"
        src = src_path.read_text(encoding="utf-8")
        tree = ast.parse(src, filename=str(src_path))
        wanted = {
            "sanitize_event_title",
            "format_today_badge",
            "_unfold_ics_lines",
            "_parse_ics_dtstart",
            "parse_ics_events",
            "_load_local_ics_events_for_month",
            "load_calendar_events_for_month",
        }
        selected = [
            node
            for node in tree.body
            if isinstance(node, ast.FunctionDef) and node.name in wanted
        ]
        mod = ast.Module(body=selected, type_ignores=[])
        import datetime as _dt
        ns = {
            "os": os,
            "datetime": _dt,
            "MAX_ICS_BYTES": 2 * 1024 * 1024,
            "MAX_ICS_FILES": 25,
            "_load_eds_events_for_month": lambda _y, _m: (_ for _ in ()).throw(RuntimeError("no eds")),
        }
        exec(compile(mod, str(src_path), "exec"), ns)

        # Sanitization & badge formatting
        self.assertEqual(ns["sanitize_event_title"]("Dentist\\, Dr. Lee\x00\nCheckup"), "Dentist, Dr. Lee Checkup")
        self.assertEqual(ns["sanitize_event_title"]("   "), "Untitled event")
        long_title = ns["sanitize_event_title"]("A" * 120, max_len=20)
        self.assertEqual(len(long_title), 20)
        self.assertTrue(long_title.endswith("…"))
        self.assertEqual(ns["format_today_badge"](0), "")
        self.assertEqual(ns["format_today_badge"](-2), "")
        self.assertEqual(ns["format_today_badge"]("2"), "")
        self.assertEqual(ns["format_today_badge"](1), "• 1 today")
        self.assertEqual(ns["format_today_badge"](3), "• 3 today")

        # ICS parsing (folded line, all-day, timed, other month ignored, symlink skipped)
        ics = (
            "BEGIN:VCALENDAR\r\n"
            "BEGIN:VEVENT\r\n"
            "DTSTART;VALUE=DATE:20270105\r\n"
            "SUMMARY:Family Dinner\r\n"
            "END:VEVENT\r\n"
            "BEGIN:VEVENT\r\n"
            "DTSTART:20270105T143000\r\n"
            "SUMMARY:Doctor \r\n"
            " Visit\r\n"
            "END:VEVENT\r\n"
            "BEGIN:VEVENT\r\n"
            "DTSTART:20270210T090000\r\n"
            "SUMMARY:Next Month\r\n"
            "END:VEVENT\r\n"
            "BEGIN:VEVENT\r\n"
            "DTSTART:NOTADATE\r\n"
            "SUMMARY:Bad Entry\r\n"
            "END:VEVENT\r\n"
            "END:VCALENDAR\r\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            cal_dir = os.path.join(tmp, "system")
            os.makedirs(cal_dir)
            with open(os.path.join(cal_dir, "calendar.ics"), "w", encoding="utf-8") as fh:
                fh.write(ics)
            # Symlink must be ignored
            outside = os.path.join(tmp, "secret.ics")
            with open(outside, "w", encoding="utf-8") as fh:
                fh.write(
                    "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20270105\n"
                    "SUMMARY:Symlink Secret\nEND:VEVENT\nEND:VCALENDAR\n"
                )
            os.symlink(outside, os.path.join(cal_dir, "linked.ics"))

            by_day = ns["load_calendar_events_for_month"](2027, 1, ics_root=cal_dir)
            self.assertEqual(list(by_day.keys()), [5])
            self.assertEqual([e["title"] for e in by_day[5]], ["Family Dinner", "Doctor Visit"])
            self.assertEqual([e["time_str"] for e in by_day[5]], ["All day", "2:30 PM"])

        # Security: GTK labels must disable Pango markup interpretation
        self.assertIn("set_use_markup(False)", src)

        # All-layout continuity via poiema-apply-theme
        apply_bin = REPO_ROOT / "files/usr/bin/poiema-apply-theme"
        themes_dir = REPO_ROOT / "files/usr/share/poiema/themes"
        with tempfile.TemporaryDirectory() as tmp:
            cfg = os.path.join(tmp, "config")
            data = os.path.join(tmp, "data")
            env = os.environ.copy()
            env.update(
                {
                    "HOME": tmp,
                    "XDG_CONFIG_HOME": cfg,
                    "XDG_DATA_HOME": data,
                    "POIEMA_THEMES_DIR": str(themes_dir),
                    "POIEMA_CONTRAST_BIN": "/bin/false",
                }
            )
            cal_auto = os.path.join(cfg, "autostart", "poiema-calendar-pill.desktop")
            for preset, expected_pos in (
                ("easy-read", None),
                ("breeze", "bottom-right"),
                ("horizon", "top-center"),
                ("ember", "top-center"),
            ):
                res = subprocess.run(
                    [str(apply_bin), preset], env=env, capture_output=True, text=True
                )
                self.assertEqual(res.returncode, 0, f"{preset} failed: {res.stderr}")
                if expected_pos is None:
                    self.assertFalse(os.path.isfile(cal_auto), preset)
                else:
                    self.assertTrue(os.path.isfile(cal_auto), preset)
                    with open(cal_auto, encoding="utf-8") as fh:
                        content = fh.read()
                    self.assertIn(f"--calendar-only --position={expected_pos}", content)


if __name__ == "__main__":
    unittest.main()
