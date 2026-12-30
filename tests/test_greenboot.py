#!/usr/bin/env python3
"""Verification tests for Project Poiema's Greenboot automatic rollback setup."""

from __future__ import annotations

import configparser
import os
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CONTAINERFILE = REPO_ROOT / "Containerfile"
GREENBOOT_CONF = REPO_ROOT / "files" / "etc" / "greenboot" / "greenboot.conf"
GREENBOOT_DROPIN = (
    REPO_ROOT
    / "files"
    / "usr"
    / "lib"
    / "systemd"
    / "system"
    / "greenboot-healthcheck.service.d"
    / "10-poiema-desktop.conf"
)
GREETER_CHECK = (
    REPO_ROOT / "files" / "usr" / "lib" / "greenboot" / "check" / "required.d" / "10-poiema-greeter.sh"
)
RECORD_ROLLBACK = (
    REPO_ROOT / "files" / "usr" / "lib" / "greenboot" / "red.d" / "10-poiema-record-rollback.sh"
)
ROLLBACK_NOTIFY = REPO_ROOT / "files" / "usr" / "bin" / "poiema-rollback-notify"
ROLLBACK_AUTOSTART = (
    REPO_ROOT / "files" / "etc" / "xdg" / "autostart" / "poiema-rollback-notify.desktop"
)
ISO_BUILD_LIVE = REPO_ROOT / "iso" / "build-live.sh"


class TestPoiemaGreenboot(unittest.TestCase):
    def test_greenboot_installed_without_dns_default_checks(self):
        cf = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn("dnf install -y greenboot", cf)
        self.assertNotIn(
            "greenboot-default-health-checks",
            cf,
            "Do not install greenboot-default-health-checks (its DNS check false-fails offline laptops)",
        )
        self.assertIn("systemctl enable greenboot-healthcheck.service", cf)
        self.assertLess(
            cf.index("systemctl enable greenboot-healthcheck.service"),
            cf.index("RUN bootc container lint"),
        )

    def test_greenboot_config_and_dropin(self):
        conf = GREENBOOT_CONF.read_text(encoding="utf-8")
        self.assertIn("GREENBOOT_MAX_BOOT_ATTEMPTS=3", conf)

        dropin = GREENBOOT_DROPIN.read_text(encoding="utf-8")
        self.assertIn("ConditionPathExists=/run/ostree-booted", dropin)
        self.assertIn("cosmic-greeter.service", dropin)
        self.assertIn("greetd.service", dropin)

    def test_greenboot_scripts_syntax_and_offline_safety(self):
        for script in (GREETER_CHECK, RECORD_ROLLBACK, ROLLBACK_NOTIFY):
            res = subprocess.run(["bash", "-n", str(script)], capture_output=True, text=True, check=False)
            self.assertEqual(res.returncode, 0, f"Syntax error in {script}: {res.stderr}")

        greeter_text = GREETER_CHECK.read_text(encoding="utf-8")
        self.assertIn("cosmic-greeter.service", greeter_text)
        self.assertIn("greetd.service", greeter_text)
        # Must remain strictly offline-safe (no curl/ping/dig/DNS queries)
        for forbidden in ("curl ", "wget ", "ping ", "dig ", "nslookup ", "nmcli "):
            self.assertNotIn(forbidden, greeter_text)

    def test_greenboot_disabled_in_live_iso(self):
        live_sh = ISO_BUILD_LIVE.read_text(encoding="utf-8")
        self.assertIn("greenboot-healthcheck.service", live_sh)
        self.assertIn("greenboot-set-rollback-trigger.service", live_sh)

    def test_rollback_notify_autostart_and_deduplication(self):
        parser = configparser.ConfigParser(interpolation=None)
        parser.read(ROLLBACK_AUTOSTART, encoding="utf-8")
        self.assertEqual(parser.get("Desktop Entry", "Exec"), "/usr/bin/poiema-rollback-notify")

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            marker = tmp_path / "rollback-occurred"
            marker.write_text("2026-12-30T22:00:00Z\n", encoding="utf-8")

            # Fake notify-send that records invocations
            fake_bin = tmp_path / "bin"
            fake_bin.mkdir()
            log_file = tmp_path / "notify.log"
            fake_notify = fake_bin / "notify-send"
            fake_notify.write_text(
                f"#!/usr/bin/env bash\necho \"$*\" >> \"{log_file}\"\n",
                encoding="utf-8",
            )
            fake_notify.chmod(fake_notify.stat().st_mode | stat.S_IEXEC)

            env = os.environ.copy()
            env["PATH"] = f"{fake_bin}:{env.get('PATH', '')}"
            env["XDG_STATE_HOME"] = str(tmp_path / "state")
            env["POIEMA_ROLLBACK_MARKER"] = str(marker)

            # First login notifies once
            r1 = subprocess.run([str(ROLLBACK_NOTIFY)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(r1.returncode, 0, r1.stderr)
            lines = log_file.read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(lines), 1)
            self.assertIn("previous working version", lines[0])

            # Second login with same rollback timestamp does not spam
            r2 = subprocess.run([str(ROLLBACK_NOTIFY)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(r2.returncode, 0, r2.stderr)
            lines2 = log_file.read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(lines2), 1)


if __name__ == "__main__":
    unittest.main()
