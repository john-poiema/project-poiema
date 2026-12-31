#!/usr/bin/env python3
"""Verification tests for Project Poiema's Live + Installable ISO pipeline."""

from __future__ import annotations

import configparser
import importlib.machinery
import importlib.util
import py_compile
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
CONTAINERFILE = REPO_ROOT / "Containerfile"
REBRAND_SH = REPO_ROOT / "build_files" / "rebrand.sh"
EASY_BAR = REPO_ROOT / "files" / "usr" / "bin" / "poiema-easy-bar"
ISO_DIR = REPO_ROOT / "iso"
ISO_CONTAINERFILE = ISO_DIR / "Containerfile"
ISO_BUILD_LIVE = ISO_DIR / "build-live.sh"
ISO_ASSEMBLE = ISO_DIR / "assemble-iso.sh"
ISO_YAML = ISO_DIR / "iso.yaml"
ANACONDA_PROFILE = ISO_DIR / "anaconda" / "profile.d" / "poiema.conf"
KS_TEMPLATE = ISO_DIR / "anaconda" / "interactive-defaults.ks.tmpl"
BOOTC_SWITCH_KS = ISO_DIR / "anaconda" / "post-scripts" / "poiema-bootc-switch.ks.tmpl"
BTRFS_ZSTD_KS = ISO_DIR / "anaconda" / "post-scripts" / "poiema-btrfs-zstd.ks"
LIVE_WELCOME = ISO_DIR / "live-welcome" / "poiema-live-welcome"
INSTALL_DESKTOP = ISO_DIR / "live-welcome" / "poiema-install.desktop"
AUTOSTART_DESKTOP = ISO_DIR / "live-welcome" / "poiema-live-welcome.desktop"
WORKFLOW_ISO = REPO_ROOT / ".github" / "workflows" / "build-iso.yml"


def _load_live_welcome_module():
    loader = importlib.machinery.SourceFileLoader("poiema_live_welcome", str(LIVE_WELCOME))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    assert spec is not None
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class TestPoiemaInstallableIso(unittest.TestCase):
    def test_base_containerfile_has_no_live_iso_leakage(self):
        text = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertNotIn("liveuser", text, "liveuser must be isolated to iso/, never in base Containerfile")
        self.assertNotIn("/etc/greetd/config.toml", text, "greetd autologin must not be in base Containerfile")
        self.assertNotIn("dracut-live", text, "dracut-live belongs only in iso/build-live.sh")
        self.assertNotIn("dmsquash-live", text, "live dracut modules belong only in iso/build-live.sh")
        self.assertNotIn("iso.yaml", text, "iso.yaml belongs only in iso/")
        self.assertFalse((REPO_ROOT / "files" / "usr" / "lib" / "bootc-image-builder" / "iso.yaml").exists())

        # bootc container lint should be the final RUN instruction
        run_lines = [line.strip() for line in text.splitlines() if line.strip().startswith("RUN ")]
        self.assertEqual(run_lines[-1], "RUN bootc container lint")

    def test_easy_bar_has_friendly_install_labels(self):
        text = EASY_BAR.read_text(encoding="utf-8")
        self.assertIn('"poiema-install": "Install"', text)
        self.assertIn('"liveinst": "Install"', text)

    def test_iso_yaml_satisfies_contract(self):
        data = yaml.safe_load(ISO_YAML.read_text(encoding="utf-8"))
        label = data["label"]
        self.assertEqual(label, "PROJECT-POIEMA")
        entries = data["grub2"]["entries"]
        self.assertGreaterEqual(len(entries), 2)
        for entry in entries:
            self.assertTrue(entry["name"])
            self.assertTrue(entry["linux"].startswith("/images/pxeboot/vmlinuz "))
            self.assertIn(f"CDLABEL={label}", entry["linux"])
            self.assertIn("rd.live.image", entry["linux"])
            self.assertEqual(entry["initrd"], "/images/pxeboot/initrd.img")
        self.assertTrue(any("nomodeset" in e["linux"] for e in entries))

    def test_anaconda_profile_matches_rebrand_os_id_and_keeps_user_creation(self):
        rebrand_text = REBRAND_SH.read_text(encoding="utf-8")
        match = re.search(r"ID=([a-z0-9_-]+)", rebrand_text)
        self.assertIsNotNone(match)
        expected_os_id = match.group(1)

        parser = configparser.ConfigParser()
        parser.read(ANACONDA_PROFILE, encoding="utf-8")

        self.assertEqual(parser.get("Profile", "profile_id"), expected_os_id)
        self.assertEqual(parser.get("Profile Detection", "os_id"), expected_os_id)
        self.assertEqual(parser.get("Storage", "default_scheme"), "BTRFS")
        self.assertIn("zstd", parser.get("Storage", "btrfs_compression"))
        self.assertEqual(parser.get("Bootloader", "efi_dir"), "fedora")

        # COSMIC Atomic does not run gnome-initial-setup, so user creation must stay enabled
        hidden_spokes = parser.get("User Interface", "hidden_spokes")
        hidden_webui = parser.get("User Interface", "hidden_webui_pages")
        self.assertNotIn("UserSpoke", hidden_spokes)
        self.assertNotIn("anaconda-screen-accounts", hidden_webui)
        self.assertIn("root-password", hidden_webui)

    def test_kickstart_is_webui_safe_and_uses_ostreecontainer(self):
        ks_text = KS_TEMPLATE.read_text(encoding="utf-8")
        # Explicit `part` or `clearpart` commands break Anaconda WebUI AUTOMATIC partitioning
        for line in ks_text.splitlines():
            stripped = line.strip()
            if not stripped or stripped.startswith("#"):
                continue
            self.assertIsNone(
                re.match(r"^(clearpart|part|autopart|zerombr)\b", stripped),
                f"Kickstart must not use explicit partitioning directive: {stripped}",
            )

        self.assertNotIn(
            "EFI/fedora",
            ks_text,
            "Kickstart must not delete /boot/efi/EFI/fedora (would damage existing Fedora dual-boot installs)",
        )
        self.assertIn(
            "ostreecontainer --url=__IMAGE_REF__:__IMAGE_TAG__ --transport=__INSTALL_TRANSPORT__",
            ks_text,
        )
        self.assertIn("%include /usr/share/anaconda/post-scripts/poiema-bootc-switch.ks", ks_text)
        self.assertIn("%include /usr/share/anaconda/post-scripts/poiema-btrfs-zstd.ks", ks_text)

        bootc_ks = BOOTC_SWITCH_KS.read_text(encoding="utf-8")
        self.assertIn(
            "bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry __IMAGE_REF__:__IMAGE_TAG__",
            bootc_ks,
        )
        self.assertIn("%post --erroronfail", bootc_ks)

        btrfs_ks = BTRFS_ZSTD_KS.read_text(encoding="utf-8")
        self.assertIn("compress=zstd:1", btrfs_ks)

    def test_assemble_iso_passes_mksquashfs_exclude_last(self):
        text = ISO_ASSEMBLE.read_text(encoding="utf-8")
        joined = re.sub(r"\\\n\s*", " ", text)
        match = re.search(r"^\s*mksquashfs [^\n]+", joined, re.MULTILINE)
        self.assertIsNotNone(match)
        cmd = match.group(0)
        self.assertNotIn(
            "-all-root",
            cmd,
            "mksquashfs must NOT use -all-root (would reset /home/liveuser and /var/lib/cosmic-greeter to root:root)",
        )
        zstd_idx = cmd.index("-comp zstd")
        exclude_idx = cmd.index("-e sysroot ostree")
        self.assertLess(zstd_idx, exclude_idx, "mksquashfs `-e` must come after `-comp zstd` (titanoboa#147)")
        self.assertIn("implantisomd5", text)

    def test_build_live_patches_cosmic_greeter_toml_with_start_cosmic(self):
        text = ISO_BUILD_LIVE.read_text(encoding="utf-8")
        non_comment = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
        self.assertIn("/etc/greetd/cosmic-greeter.toml", non_comment)
        self.assertNotIn("/etc/greetd/config.toml", non_comment, "Fedora cosmic-greeter.service reads cosmic-greeter.toml, not config.toml")
        self.assertIn('command = "start-cosmic"', non_comment)
        self.assertIn('user = "liveuser"', non_comment)
        self.assertNotIn('command = "cosmic-greeter"', non_comment, "greetd needs cosmic-greeter-start (compositor wrapper), not raw cosmic-greeter")
        self.assertIn("ConditionVirtualization=vm", non_comment)
        self.assertIn("POIEMA_LIVE_SMOKE_PASS", non_comment)

    def test_build_live_replaces_mnt_symlink_with_real_directory(self):
        text = ISO_BUILD_LIVE.read_text(encoding="utf-8")
        non_comment = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
        self.assertIn("if [[ -L /mnt ]]; then", non_comment)
        self.assertIn("rm -f /mnt", non_comment)
        self.assertIn("mkdir -p /mnt", non_comment)
        self.assertIn("mnt_real_dir=", non_comment)

    def test_shell_scripts_pass_bash_syntax_check(self):
        smoke_live = REPO_ROOT / "tests" / "qemu-smoke-live-iso.sh"
        self.assertTrue(smoke_live.is_file())
        for script in (ISO_BUILD_LIVE, ISO_ASSEMBLE, smoke_live):
            result = subprocess.run(
                ["bash", "-n", str(script)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, f"Syntax error in {script}: {result.stderr}")

    def test_live_welcome_compiles_and_parses_metadata(self):
        py_compile.compile(str(LIVE_WELCOME), doraise=True)
        mod = _load_live_welcome_module()

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            default_meta = mod.load_live_metadata(tmp_path / "missing.env")
            self.assertFalse(mod.is_offline_payload(default_meta))

            env_file = tmp_path / "poiema-live-iso.env"
            env_file.write_text(
                "POIEMA_LIVE_IMAGE_REF=ghcr.io/john-poiema/project-poiema\n"
                "POIEMA_LIVE_IMAGE_TAG=alpha-3\n"
                "POIEMA_LIVE_OFFLINE_PAYLOAD=true\n",
                encoding="utf-8",
            )
            meta = mod.load_live_metadata(env_file)
            self.assertEqual(meta["POIEMA_LIVE_IMAGE_TAG"], "alpha-3")
            self.assertTrue(mod.is_offline_payload(meta))

    def test_desktop_files_are_valid(self):
        for path in (INSTALL_DESKTOP, AUTOSTART_DESKTOP):
            parser = configparser.ConfigParser(interpolation=None)
            parser.read(path, encoding="utf-8")
            self.assertTrue(parser.has_section("Desktop Entry"))
            self.assertEqual(parser.get("Desktop Entry", "Type"), "Application")
            self.assertTrue(parser.get("Desktop Entry", "Exec").startswith("/usr/bin/poiema-live-welcome"))

    def test_build_iso_workflow_is_valid_yaml_and_uses_draft_then_publish(self):
        workflow = yaml.safe_load(WORKFLOW_ISO.read_text(encoding="utf-8"))
        self.assertIn("jobs", workflow)
        self.assertIn("build-iso", workflow["jobs"])
        steps = workflow["jobs"]["build-iso"]["steps"]
        step_names = [step["name"] for step in steps]

        # Fail-fast immutable release check must run before building
        self.assertTrue(any("immutable" in name.lower() for name in step_names))
        check_idx = next(i for i, n in enumerate(step_names) if "immutable" in n.lower())
        build_idx = next(i for i, n in enumerate(step_names) if "live iso container layer" in n.lower())
        self.assertLess(check_idx, build_idx)

        # Live ISO QEMU smoke test must run after assembling and before uploading to SourceForge / GitHub
        assemble_idx = next(i for i, n in enumerate(step_names) if "Assemble zstd-compressed Live ISO" in n)
        smoke_idx = next(i for i, n in enumerate(step_names) if "Smoke-boot Live ISO in headless UEFI QEMU" in n)
        sf_idx = next(i for i, s in enumerate(steps) if s.get("id") == "sourceforge")
        self.assertLess(assemble_idx, smoke_idx)
        self.assertLess(smoke_idx, sf_idx)
        self.assertIn("./tests/qemu-smoke-live-iso.sh", steps[smoke_idx]["run"])

        # Draft creation must precede publish step
        draft_step = next(s for s in steps if s.get("uses", "").startswith("softprops/action-gh-release"))
        self.assertIs(draft_step["with"]["draft"], True)
        self.assertIs(draft_step["with"]["prerelease"], True)

        publish_step = next(s for s in steps if "Publish Draft GitHub Release" in s["name"])
        self.assertIn("gh release edit", publish_step["run"])
        self.assertIn("--draft=false", publish_step["run"])

        # Split-chunk checksum verification and Windows + Linux reassembly instructions
        split_step = next(s for s in steps if "Prepare Release Assets" in s["name"])
        self.assertIn("REASSEMBLED_SHA", split_step["run"])
        self.assertIn("copy /b", split_step["run"])
        self.assertIn("cat ${ISO_NAME}.part-*", split_step["run"])

        # Every inline shell step in build-iso.yml must pass bash -n (after stripping GitHub expressions)
        for step in steps:
            if "run" not in step:
                continue
            sanitized = re.sub(r"\$\{\{[^}]+\}\}", "PLACEHOLDER", step["run"])
            result = subprocess.run(
                ["bash", "-n"],
                input=sanitized,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(
                result.returncode,
                0,
                f"Bash syntax error in workflow step '{step['name']}': {result.stderr}",
            )

    def test_installer_icon_assets_and_live_wiring(self):
        icons_root = ISO_DIR / "live-welcome" / "icons"
        for sz in (64, 128, 256, 512):
            png = icons_root / f"{sz}x{sz}" / "apps" / "poiema-install.png"
            self.assertTrue(png.is_file(), f"Missing installer PNG icon: {png}")
            self.assertEqual(png.read_bytes()[:8], b"\x89PNG\r\n\x1a\n")

        svg = ISO_DIR / "live-welcome" / "poiema-install.svg"
        self.assertTrue(svg.is_file(), "Missing scalable SVG installer icon for Anaconda")
        svg_text = svg.read_text(encoding="utf-8")
        self.assertIn("<svg", svg_text)
        self.assertIn("</svg>", svg_text)

        parser = configparser.ConfigParser(interpolation=None)
        parser.read(INSTALL_DESKTOP, encoding="utf-8")
        self.assertEqual(parser.get("Desktop Entry", "Icon"), "poiema-install")

        self.assertIn('new_from_icon_name("poiema-install")', LIVE_WELCOME.read_text(encoding="utf-8"))

        build_live = ISO_BUILD_LIVE.read_text(encoding="utf-8")
        self.assertIn('"org.mozilla.firefox"', build_live)
        self.assertIn("poiema-install.svg", build_live)
        self.assertIn("live-welcome/icons", build_live)
        self.assertIn("easy_bar_running", build_live)
        self.assertIn("/usr/share/applications/org.projectpoiema.LiveWelcome.desktop", build_live)
        self.assertIn("StartupWMClass=org.projectpoiema.LiveWelcome", build_live)

        welcome_desktop = configparser.ConfigParser(interpolation=None)
        welcome_desktop.read(
            REPO_ROOT / "files" / "usr" / "share" / "applications" / "poiema-welcome.desktop",
            encoding="utf-8",
        )
        self.assertEqual(welcome_desktop.get("Desktop Entry", "Icon"), "poiema-welcome")
        self.assertEqual(
            welcome_desktop.get("Desktop Entry", "StartupWMClass"),
            "org.projectpoiema.Welcome",
        )

    def test_iso_containerfile_uses_build_live_and_cleans_temp(self):
        text = ISO_CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn("ARG BASE_IMAGE=", text)
        self.assertIn("/tmp/poiema-iso/build-live.sh", text)
        self.assertIn("rm -rf /tmp/poiema-iso", text)


if __name__ == "__main__":
    unittest.main()
