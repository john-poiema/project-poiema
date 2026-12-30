#!/usr/bin/env python3
"""Verification tests for Project Poiema's gated CI test -> boot-smoke -> promote pipeline."""

from __future__ import annotations

import re
import subprocess
import unittest
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
BUILD_WORKFLOW = REPO_ROOT / ".github" / "workflows" / "build.yml"
CONTAINERFILE = REPO_ROOT / "Containerfile"
VERIFY_IMAGE = REPO_ROOT / "tests" / "verify-image.sh"
QEMU_SMOKE = REPO_ROOT / "tests" / "qemu-smoke-boot.sh"
DISK_SMOKE = REPO_ROOT / "disk_config" / "disk-smoke.toml"


class TestPoiemaGatedCiPipeline(unittest.TestCase):
    def test_build_workflow_gates_promotion_behind_tests_and_qemu_boot(self):
        workflow = yaml.safe_load(BUILD_WORKFLOW.read_text(encoding="utf-8"))
        jobs = workflow["jobs"]

        # 3-stage pipeline: test -> build_push (:candidate) -> smoke_boot_and_promote (:latest)
        self.assertIn("test", jobs)
        self.assertIn("build_push", jobs)
        self.assertIn("smoke_boot_and_promote", jobs)
        self.assertEqual(jobs["build_push"]["needs"], ["test"])
        self.assertEqual(jobs["smoke_boot_and_promote"]["needs"], ["build_push"])

        # build_push must verify the built image and push ONLY :candidate (never :latest directly)
        build_steps = jobs["build_push"]["steps"]
        verify_step = next(s for s in build_steps if s.get("id") == "verify-built-image")
        self.assertIn("./tests/verify-image.sh", verify_step["run"])

        push_step = next(s for s in build_steps if s.get("id") == "push-image")
        self.assertIn(":candidate", push_step["run"])
        self.assertNotIn(":${tag}", push_step["run"])

        # smoke_boot_and_promote must boot the exact candidate digest and promote with --preserve-digests
        smoke_steps = jobs["smoke_boot_and_promote"]["steps"]
        boot_step = next(s for s in smoke_steps if s.get("id") == "boot")
        self.assertIn("./tests/qemu-smoke-boot.sh", boot_step["run"])
        self.assertIn('GITHUB_OUTPUT="${GITHUB_OUTPUT}"', boot_step["run"])

        promote_step = next(
            s for s in smoke_steps if "Promote verified candidate digest" in s["name"]
        )
        self.assertIn("steps.boot.outputs.passed == 'true'", promote_step["if"])
        self.assertIn("skopeo copy --preserve-digests", promote_step["run"])
        self.assertIn('cosign verify --key cosign.pub "${PINNED_REF}"', promote_step["run"])
        self.assertIn('cosign verify --key cosign.pub "${IMAGE_BASE}:latest"', promote_step["run"])

        # Every inline shell step in build.yml must pass bash -n
        for job_name, job in jobs.items():
            for step in job["steps"]:
                if "run" not in step:
                    continue
                sanitized = re.sub(r"\$\{\{[^}]+\}\}", "PLACEHOLDER", step["run"])
                res = subprocess.run(
                    ["bash", "-n"],
                    input=sanitized,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(
                    res.returncode,
                    0,
                    f"Bash syntax error in {job_name} / '{step['name']}': {res.stderr}",
                )

    def test_verification_scripts_pass_bash_syntax_check(self):
        for script in (VERIFY_IMAGE, QEMU_SMOKE):
            res = subprocess.run(
                ["bash", "-n", str(script)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, f"Syntax error in {script}: {res.stderr}")

    def test_disk_smoke_config_enables_serial_console_and_status(self):
        text = DISK_SMOKE.read_text(encoding="utf-8")
        self.assertIn("console=ttyS0,115200n8", text)
        self.assertIn("systemd.show_status=true", text)

    def test_containerfile_runs_rust_unit_tests(self):
        text = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn("cargo test --locked", text)


if __name__ == "__main__":
    unittest.main()
