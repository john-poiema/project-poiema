#!/usr/bin/env python3
"""Acceptance and regression tests for Poiema Care's two-plane update system.

Verifies:
1. Application plane (Flatpak) updates run via Poiema-managed systemd units
   (--system and --user), clean unused runtimes, and NEVER trigger an OS restart prompt.
2. System plane (bootc / rpm-ostree) stages OS updates without forced reboots,
   and ONLY a staged OS deployment triggers "System restart needed" and poiema-update-notify.
3. Hands-off guards defer cleanly when offline, metered, or on low battery without
   falsely reporting "Apps are up to date".
4. Live ISO isolation, Containerfile packaging, and verify-image.sh checks stay consistent.
"""

from __future__ import annotations

import configparser
import json
import os
import py_compile
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
FLATPAK_UPDATER = REPO_ROOT / "files" / "usr" / "bin" / "poiema-flatpak-update"
CARE_STATUS = REPO_ROOT / "files" / "usr" / "bin" / "poiema-care-status"
UPDATE_NOTIFY = REPO_ROOT / "files" / "usr" / "bin" / "poiema-update-notify"
CONTAINERFILE = REPO_ROOT / "Containerfile"
VERIFY_IMAGE = REPO_ROOT / "tests" / "verify-image.sh"
BUILD_LIVE = REPO_ROOT / "iso" / "build-live.sh"


def _write_executable(path: Path, content: str) -> None:
    path.write_text(content, encoding="utf-8")
    path.chmod(0o755)


class TestPoiemaCareTwoPlaneUpdates(unittest.TestCase):
    def _make_env(self, tmp: Path, bin_dir: Path, extra: dict[str, str] | None = None) -> dict[str, str]:
        env = os.environ.copy()
        env["PATH"] = f"{bin_dir}:{env.get('PATH', '')}"
        env["HOME"] = str(tmp / "home")
        env["XDG_STATE_HOME"] = str(tmp / "state")
        env["XDG_RUNTIME_DIR"] = str(tmp / "run")
        env["POIEMA_CARE_SYSTEM_STATE_FILE"] = str(tmp / "var-care" / "apps-system.json")
        env["POIEMA_CARE_USER_STATE_FILE"] = str(tmp / "state" / "poiema" / "care" / "apps-user.json")
        env["POIEMA_CARE_NETWORK_STATE"] = "online"
        env["POIEMA_CARE_POWER_SUPPLY_DIR"] = str(tmp / "no-battery")
        (tmp / "home").mkdir(parents=True, exist_ok=True)
        (tmp / "state").mkdir(parents=True, exist_ok=True)
        (tmp / "run").mkdir(parents=True, exist_ok=True)
        if extra:
            env.update(extra)
        return env

    def test_scripts_compile_and_are_executable(self):
        for script in (FLATPAK_UPDATER, CARE_STATUS):
            self.assertTrue(script.is_file(), f"Missing script: {script}")
            self.assertTrue(os.access(script, os.X_OK), f"Script not executable: {script}")
            py_compile.compile(str(script), doraise=True)

    def test_flatpak_update_deploys_older_build_without_requesting_restart(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            bin_dir = tmp / "bin"
            bin_dir.mkdir()
            log_file = tmp / "flatpak.log"
            notify_log = tmp / "notify.log"

            _write_executable(
                bin_dir / "flatpak",
                f"""#!/usr/bin/env bash
echo "$*" >> "{log_file}"
if [[ "$2" == "remotes" ]]; then
  echo "flathub"
  exit 0
fi
if [[ "$2" == "update" ]]; then
  echo "Looking for updates..."
  echo "1.\torg.mozilla.firefox\tstable\tu\tflathub"
  echo "Updating 1/1..."
  echo "Updates complete."
  exit 0
fi
if [[ "$2" == "uninstall" ]]; then
  echo "Nothing unused to uninstall"
  exit 0
fi
exit 0
""",
            )
            _write_executable(
                bin_dir / "bootc",
                '#!/usr/bin/env bash\necho \'{"status":{"booted":{"image":{"imageDigest":"sha256:aaa"}},"staged":null}}\'\n',
            )
            _write_executable(
                bin_dir / "rpm-ostree",
                '#!/usr/bin/env bash\necho \'{"deployments":[{"booted":true,"staged":false,"checksum":"aaa"}]}\'\n',
            )
            _write_executable(
                bin_dir / "notify-send",
                f'#!/usr/bin/env bash\necho "$*" >> "{notify_log}"\n',
            )

            env = self._make_env(tmp, bin_dir)

            # 1. Run the Poiema-managed Flatpak updater for user scope
            res = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--json"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            payload = json.loads(res.stdout)
            self.assertEqual(payload["status"], "updated")
            self.assertGreaterEqual(payload["updated_count"], 1)
            self.assertIsNotNone(payload["last_success"])

            # Confirm exact non-interactive update + unused runtime cleanup commands ran
            calls = log_file.read_text(encoding="utf-8").splitlines()
            self.assertIn("--user remotes --columns=name", calls)
            self.assertIn("--user update --noninteractive --assumeyes", calls)
            self.assertIn("--user uninstall --unused --noninteractive --assumeyes", calls)

            # 2. Poiema Care reports Apps up to date AND System does NOT need restart
            care_res = subprocess.run(
                [str(CARE_STATUS), "--json"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(care_res.returncode, 0, care_res.stderr)
            care = json.loads(care_res.stdout)
            self.assertEqual(care["apps"]["state"], "up_to_date")
            self.assertEqual(care["apps"]["label"], "Apps are up to date")
            self.assertEqual(care["system"]["state"], "up_to_date")
            self.assertFalse(care["system"]["restart_needed"])
            self.assertEqual(care["system"]["label"], "System is up to date")

            # 3. Gentle restart notifier must NOT fire for Flatpak-only updates
            notify_res = subprocess.run([str(UPDATE_NOTIFY)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(notify_res.returncode, 0, notify_res.stderr)
            self.assertFalse(notify_log.exists(), "Flatpak updates must never trigger a system restart notification")

    def test_staged_os_deployment_triggers_restart_independently(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            bin_dir = tmp / "bin"
            bin_dir.mkdir()
            notify_log = tmp / "notify.log"

            _write_executable(
                bin_dir / "bootc",
                '#!/usr/bin/env bash\necho \'{"status":{"booted":{"image":{"imageDigest":"sha256:old"}},"staged":{"image":{"imageDigest":"sha256:new999"}}}}\'\n',
            )
            _write_executable(
                bin_dir / "notify-send",
                f'#!/usr/bin/env bash\necho "$*" >> "{notify_log}"\n',
            )

            env = self._make_env(tmp, bin_dir)
            # Pre-populate clean apps state
            user_state = Path(env["POIEMA_CARE_USER_STATE_FILE"])
            user_state.parent.mkdir(parents=True, exist_ok=True)
            user_state.write_text(
                json.dumps(
                    {
                        "scope": "user",
                        "status": "up_to_date",
                        "updated_count": 0,
                        "last_attempt": "2027-01-01T16:00:00Z",
                        "last_success": "2027-01-01T16:00:00Z",
                        "message": "Apps are up to date.",
                    }
                ),
                encoding="utf-8",
            )

            care_res = subprocess.run(
                [str(CARE_STATUS), "--json"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(care_res.returncode, 0, care_res.stderr)
            care = json.loads(care_res.stdout)
            self.assertEqual(care["apps"]["label"], "Apps are up to date")
            self.assertEqual(care["system"]["state"], "restart_needed")
            self.assertTrue(care["system"]["restart_needed"])
            self.assertEqual(care["system"]["staged_revision"], "sha256:new999")
            self.assertEqual(care["system"]["label"], "System restart needed")

            # Verify plain-English CLI output reports both states separately
            plain_res = subprocess.run([str(CARE_STATUS)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(plain_res.returncode, 0)
            self.assertIn("Apps: Apps are up to date", plain_res.stdout)
            self.assertIn("System: System restart needed", plain_res.stdout)

            # Verify poiema-update-notify sends exactly one notice for the staged OS update
            subprocess.run([str(UPDATE_NOTIFY)], env=env, check=True)
            subprocess.run([str(UPDATE_NOTIFY)], env=env, check=True)
            self.assertEqual(len(notify_log.read_text(encoding="utf-8").splitlines()), 1)

            # Also verify rpm-ostree fallback when bootc returns no staged deployment
            _write_executable(bin_dir / "bootc", '#!/usr/bin/env bash\necho \'{"status":{"staged":null}}\'\n')
            _write_executable(
                bin_dir / "rpm-ostree",
                '#!/usr/bin/env bash\necho \'{"deployments":[{"staged":true,"checksum":"ostree777"},{"booted":true,"checksum":"ostree111"}]}\'\n',
            )
            care_fallback = json.loads(
                subprocess.run([str(CARE_STATUS), "--json"], env=env, capture_output=True, text=True, check=True).stdout
            )
            self.assertTrue(care_fallback["system"]["restart_needed"])
            self.assertEqual(care_fallback["system"]["source"], "rpm-ostree")
            self.assertEqual(care_fallback["system"]["staged_revision"], "ostree777")

    def test_hands_off_guards_offline_metered_battery_error_and_force(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            bin_dir = tmp / "bin"
            bin_dir.mkdir()
            calls_log = tmp / "calls.log"

            _write_executable(
                bin_dir / "flatpak",
                f"""#!/usr/bin/env bash
echo "$*" >> "{calls_log}"
if [[ "$2" == "remotes" ]]; then
  echo "flathub"
  exit 0
fi
if [[ "${{FAKE_FLATPAK_FAIL:-0}}" == "1" ]]; then
  echo "error: GPG verification failed on remote" >&2
  exit 1
fi
echo "Nothing to do."
exit 0
""",
            )
            _write_executable(bin_dir / "bootc", '#!/usr/bin/env bash\necho \'{"status":{"staged":null}}\'\n')

            # 1. Offline guard -> exits 0, records offline, Poiema Care does NOT lie "Apps are up to date"
            env_off = self._make_env(tmp, bin_dir, {"POIEMA_CARE_NETWORK_STATE": "offline"})
            res_off = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--json"], env=env_off, capture_output=True, text=True, check=False
            )
            self.assertEqual(res_off.returncode, 0)
            self.assertEqual(json.loads(res_off.stdout)["status"], "offline")
            self.assertFalse(calls_log.exists(), "Offline guard must skip invoking flatpak")

            care_off = json.loads(
                subprocess.run([str(CARE_STATUS), "--json"], env=env_off, capture_output=True, text=True, check=True).stdout
            )
            self.assertEqual(care_off["apps"]["state"], "offline")
            self.assertNotEqual(care_off["apps"]["label"], "Apps are up to date")

            # 2. Metered network guard -> exits 0, defers cleanly
            env_met = self._make_env(tmp, bin_dir, {"POIEMA_CARE_NETWORK_STATE": "metered"})
            res_met = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--json"], env=env_met, capture_output=True, text=True, check=False
            )
            self.assertEqual(res_met.returncode, 0)
            self.assertEqual(json.loads(res_met.stdout)["status"], "deferred_metered")
            care_met = json.loads(
                subprocess.run([str(CARE_STATUS), "--json"], env=env_met, capture_output=True, text=True, check=True).stdout
            )
            self.assertEqual(care_met["apps"]["state"], "deferred")

            # 3. Low battery guard (<20% discharging, AC offline) -> exits 0, defers cleanly
            ps_dir = tmp / "power_supply"
            (ps_dir / "AC").mkdir(parents=True)
            (ps_dir / "AC" / "type").write_text("Mains\n", encoding="utf-8")
            (ps_dir / "AC" / "online").write_text("0\n", encoding="utf-8")
            (ps_dir / "BAT0").mkdir(parents=True)
            (ps_dir / "BAT0" / "type").write_text("Battery\n", encoding="utf-8")
            (ps_dir / "BAT0" / "status").write_text("Discharging\n", encoding="utf-8")
            (ps_dir / "BAT0" / "capacity").write_text("12\n", encoding="utf-8")

            env_bat = self._make_env(tmp, bin_dir, {"POIEMA_CARE_POWER_SUPPLY_DIR": str(ps_dir)})
            res_bat = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--json"], env=env_bat, capture_output=True, text=True, check=False
            )
            self.assertEqual(res_bat.returncode, 0)
            self.assertEqual(json.loads(res_bat.stdout)["status"], "deferred_battery")

            # 4. --force bypasses metered & low-battery guards for explicit manual checks
            res_force = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--force", "--json"],
                env=env_bat,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res_force.returncode, 0)
            self.assertEqual(json.loads(res_force.stdout)["status"], "up_to_date")
            self.assertTrue(calls_log.exists())

            # 5. Genuine Flatpak failure -> non-zero exit and error status (preserving prior last_success)
            env_err = self._make_env(tmp, bin_dir, {"FAKE_FLATPAK_FAIL": "1"})
            res_err = subprocess.run(
                [str(FLATPAK_UPDATER), "--user", "--json"], env=env_err, capture_output=True, text=True, check=False
            )
            self.assertEqual(res_err.returncode, 1)
            err_payload = json.loads(res_err.stdout)
            self.assertEqual(err_payload["status"], "error")
            self.assertIsNotNone(err_payload["last_success"])
            care_err = json.loads(
                subprocess.run([str(CARE_STATUS), "--json"], env=env_err, capture_output=True, text=True, check=True).stdout
            )
            self.assertEqual(care_err["apps"]["state"], "error")

    def test_system_scope_permissions_and_zero_remotes_noop(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            bin_dir = tmp / "bin"
            bin_dir.mkdir()
            calls_log = tmp / "sys_calls.log"

            _write_executable(
                bin_dir / "flatpak",
                f"""#!/usr/bin/env bash
echo "$*" >> "{calls_log}"
if [[ "$2" == "remotes" ]]; then
  exit 0
fi
exit 1
""",
            )
            sys_state = tmp / "var-care" / "apps-system.json"
            env = self._make_env(tmp, bin_dir, {"POIEMA_CARE_STATE_FILE": str(sys_state)})
            res = subprocess.run(
                [str(FLATPAK_UPDATER), "--system", "--json"], env=env, capture_output=True, text=True, check=False
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(json.loads(res.stdout)["status"], "up_to_date")
            # System state file must be world-readable so user-session Poiema Care can read it
            mode = stat.S_IMODE(sys_state.stat().st_mode)
            self.assertEqual(mode, 0o644)
            # Must NOT try to mutate remotes or run flatpak update when no remotes are configured
            calls = calls_log.read_text(encoding="utf-8").splitlines()
            self.assertEqual(calls, ["--system remotes --columns=name"])

    def test_systemd_units_packaging_and_live_iso_isolation(self):
        sys_svc = REPO_ROOT / "files/usr/lib/systemd/system/poiema-flatpak-update.service"
        sys_tmr = REPO_ROOT / "files/usr/lib/systemd/system/poiema-flatpak-update.timer"
        usr_svc = REPO_ROOT / "files/usr/lib/systemd/user/poiema-flatpak-update.service"
        usr_tmr = REPO_ROOT / "files/usr/lib/systemd/user/poiema-flatpak-update.timer"

        for unit in (sys_svc, sys_tmr, usr_svc, usr_tmr):
            self.assertTrue(unit.is_file(), f"Missing systemd unit: {unit}")
            parser = configparser.ConfigParser(interpolation=None)
            parser.read(unit, encoding="utf-8")
            self.assertEqual(parser.get("Unit", "ConditionPathExists"), "/run/ostree-booted")

        sys_svc_cfg = configparser.ConfigParser(interpolation=None)
        sys_svc_cfg.read(sys_svc, encoding="utf-8")
        self.assertEqual(sys_svc_cfg.get("Service", "ExecStart"), "/usr/bin/poiema-flatpak-update --system")
        self.assertEqual(sys_svc_cfg.get("Service", "Nice"), "10")
        self.assertEqual(sys_svc_cfg.get("Service", "IOSchedulingClass"), "idle")
        self.assertEqual(sys_svc_cfg.get("Service", "StateDirectory"), "poiema/care")

        usr_svc_cfg = configparser.ConfigParser(interpolation=None)
        usr_svc_cfg.read(usr_svc, encoding="utf-8")
        self.assertEqual(usr_svc_cfg.get("Service", "ExecStart"), "/usr/bin/poiema-flatpak-update --user")

        for tmr in (sys_tmr, usr_tmr):
            cfg = configparser.ConfigParser(interpolation=None)
            cfg.read(tmr, encoding="utf-8")
            self.assertEqual(cfg.get("Timer", "Persistent"), "true")
            self.assertTrue(cfg.has_option("Timer", "RandomizedDelaySec"))
            self.assertEqual(cfg.get("Install", "WantedBy"), "timers.target")

        # Never rely on mythical generic flatpak.timer or UnattendedUpdates=true
        for cfg_file in (CONTAINERFILE, VERIFY_IMAGE, BUILD_LIVE, sys_svc, sys_tmr, usr_svc, usr_tmr):
            text = cfg_file.read_text(encoding="utf-8")
            self.assertNotIn("UnattendedUpdates=true", text)
            self.assertNotIn(" flatpak.timer", text)

        cf = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn("COPY files/usr/bin/poiema-flatpak-update /usr/bin/poiema-flatpak-update", cf)
        self.assertIn("COPY files/usr/bin/poiema-care-status /usr/bin/poiema-care-status", cf)
        self.assertIn("systemctl enable bootc-fetch-apply-updates.timer poiema-flatpak-update.timer", cf)
        self.assertIn("systemctl --global enable poiema-update-notify.timer poiema-flatpak-update.timer", cf)

        live = BUILD_LIVE.read_text(encoding="utf-8")
        self.assertGreaterEqual(live.count("poiema-flatpak-update.timer"), 2)

        verify = VERIFY_IMAGE.read_text(encoding="utf-8")
        self.assertIn("/usr/bin/poiema-flatpak-update", verify)
        self.assertIn("/usr/bin/poiema-care-status", verify)
        self.assertIn("systemctl is-enabled poiema-flatpak-update.timer", verify)


if __name__ == "__main__":
    unittest.main()
