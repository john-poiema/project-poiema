#!/usr/bin/env python3
"""Tests for the Poiema Welcome first-use walkthrough (no display required)."""

from __future__ import annotations

import importlib.machinery
import importlib.util
import py_compile
import re
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
WELCOME = REPO_ROOT / "files" / "usr" / "bin" / "poiema-welcome"
COMPUTER_UI = REPO_ROOT / "src" / "poiema-app-hub" / "src" / "ui" / "computer.rs"
CATALOG = REPO_ROOT / "src" / "poiema-app-hub" / "src" / "catalog.rs"
HOME_MAIN = REPO_ROOT / "src" / "poiema-app-hub" / "src" / "main.rs"


def _load_welcome():
    loader = importlib.machinery.SourceFileLoader("poiema_welcome", str(WELCOME))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class WelcomeTourTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        py_compile.compile(str(WELCOME), doraise=True)
        cls.mod = _load_welcome()

    def test_imports_without_gtk(self):
        # GTK must only be imported lazily so CI (and these tests) never need a display.
        self.assertIsNone(self.mod.Gtk)
        self.assertNotRegex(WELCOME.read_text(encoding="utf-8"), r"(?m)^(import gi|from gi)")

    def test_walkthrough_covers_setup_and_navigation(self):
        ids = self.mod.PAGE_IDS
        self.assertEqual(ids[0], "welcome")
        self.assertEqual(ids[-1], "done")
        self.assertEqual(len(ids), len(set(ids)))
        for required in ("look", "comfort", "accounts", "desktop", "home",
                         "computer", "myapps", "getapps", "safety"):
            self.assertIn(required, ids)
        for page in self.mod.PAGES:
            self.assertIn(page["section"], self.mod.SECTIONS)
            for _label, cmd in page.get("actions", []):
                self.assertIsInstance(cmd, list)
                self.assertTrue(all(isinstance(part, str) for part in cmd))

    def test_original_setup_actions_are_preserved(self):
        cmds = [cmd for page in self.mod.PAGES for _l, cmd in page.get("actions", [])]
        self.assertIn(["poiema-layout-picker"], cmds)
        self.assertIn(["cosmic-settings"], cmds)
        self.assertIn(["gnome-online-accounts-gtk"], cmds)
        self.assertIn(["poiema-home", "--tab=get-apps"], cmds)
        self.assertIn('launch(["deja-dup"])', WELCOME.read_text(encoding="utf-8"))

    def test_home_tab_arguments_are_understood_by_poiema_home(self):
        main_rs = HOME_MAIN.read_text(encoding="utf-8")
        cmds = [cmd for page in self.mod.PAGES for _l, cmd in page.get("actions", [])]
        cmds += [cmd for _q, _a, cmd in self.mod.quick_reference("easy-read") if cmd]
        for cmd in cmds:
            if cmd[0] == "poiema-home" and len(cmd) > 1:
                tab = cmd[1].split("=", 1)[1]
                self.assertIn(f'"{tab}"', main_rs, f"poiema-home does not accept --tab={tab}")

    def test_layout_detection(self):
        detect = self.mod.detect_current_layout
        with tempfile.TemporaryDirectory() as tmp:
            cfg = Path(tmp)
            self.assertIsNone(detect(cfg))

            panel = cfg / "cosmic" / "com.system76.CosmicPanel.Panel" / "v1"
            panel.mkdir(parents=True)
            (panel / "anchor").write_text("Bottom", encoding="utf-8")
            self.assertEqual(detect(cfg), "breeze")

            (panel / "anchor").write_text("Top", encoding="utf-8")
            entries = cfg / "cosmic" / "com.system76.CosmicPanel" / "v1"
            entries.mkdir(parents=True)
            (entries / "entries").write_text('["Panel", "Dock"]', encoding="utf-8")
            self.assertEqual(detect(cfg), "horizon")

            mode = cfg / "cosmic" / "com.system76.CosmicTheme.Mode" / "v1"
            mode.mkdir(parents=True)
            (mode / "is_dark").write_text("true", encoding="utf-8")
            self.assertEqual(detect(cfg), "ember")

            (cfg / "autostart").mkdir()
            (cfg / "autostart" / "poiema-easy-bar.desktop").write_text("", encoding="utf-8")
            self.assertEqual(detect(cfg), "easy-read")

    def test_bar_guide_is_layout_aware(self):
        for layout in ("easy-read", "breeze", "horizon", "ember", None):
            items = self.mod.bar_guide(layout)
            keys = [k for k, _t, _d in items]
            self.assertIn("home", keys)
            self.assertIn("power", keys)
            self.assertEqual(len(keys), len(set(keys)))
            self.assertTrue(self.mod.home_button_hint(layout))
        self.assertIn("weather", [k for k, _t, _d in self.mod.bar_guide("easy-read")])
        self.assertNotIn("weather", [k for k, _t, _d in self.mod.bar_guide("horizon")])
        self.assertIn("left", self.mod.home_button_hint("ember"))
        self.assertIn("Home button", self.mod.home_button_hint("easy-read"))

    def test_quick_reference_mentions_real_home_locations(self):
        catalog = CATALOG.read_text(encoding="utf-8")
        answers = " ".join(a for _q, a, _c in self.mod.quick_reference("breeze"))
        for name in re.findall(r"My Computer → ([A-Z][\w &]+?)\.", answers):
            self.assertIn(f'name: "{name}"', catalog, f"Poiema Home has no '{name}' action")
        self.assertIn("Welcome Guide", COMPUTER_UI.read_text(encoding="utf-8"))

    def test_cli_and_login_flag(self):
        parse = self.mod.parse_args
        self.assertEqual(parse([]), (False, None))
        self.assertEqual(parse(["--autostart"]), (True, None))
        self.assertEqual(parse(["--page=home"]), (False, "home"))
        self.assertEqual(parse(["--page", "getapps"]), (False, "getapps"))
        self.assertEqual(parse(["--page=nope"]), (False, None))
        self.assertEqual(self.mod.page_index("done"), len(self.mod.PAGES) - 1)
        self.assertEqual(self.mod.page_index(None), 0)

        with tempfile.TemporaryDirectory() as tmp:
            flag = Path(tmp) / "cfg" / "poiema-welcome-done"
            self.assertTrue(self.mod.shows_at_login(flag))
            self.mod.set_show_at_login(False, flag)
            self.assertFalse(self.mod.shows_at_login(flag))
            self.mod.set_show_at_login(True, flag)
            self.assertTrue(self.mod.shows_at_login(flag))

            # --autostart exits quietly once the tour is finished
            self.mod.FLAG_FILE = flag
            self.mod.set_show_at_login(False, flag)
            self.assertEqual(self.mod.main(["--autostart"]), 0)


if __name__ == "__main__":
    unittest.main()
