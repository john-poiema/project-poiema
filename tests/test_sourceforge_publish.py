#!/usr/bin/env python3
"""Tests for SourceForge single-file ISO publishing script and GitHub Actions workflows."""

from __future__ import annotations

import hashlib
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
PUBLISH_SCRIPT = REPO_ROOT / "iso" / "publish-sourceforge.sh"
WORKFLOW_SF = REPO_ROOT / ".github" / "workflows" / "publish-sourceforge.yml"
WORKFLOW_ISO = REPO_ROOT / ".github" / "workflows" / "build-iso.yml"
DOCS_SF = REPO_ROOT / "docs" / "sourceforge-hosting.md"


class TestSourceForgePublishing(unittest.TestCase):
    def test_publish_script_is_executable_and_valid_bash(self):
        self.assertTrue(PUBLISH_SCRIPT.is_file(), "iso/publish-sourceforge.sh must exist")
        self.assertTrue(os.access(PUBLISH_SCRIPT, os.X_OK), "iso/publish-sourceforge.sh must be executable")
        result = subprocess.run(
            ["bash", "-n", str(PUBLISH_SCRIPT)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, f"Syntax error in {PUBLISH_SCRIPT}: {result.stderr}")

    def test_publish_script_dry_run_stages_files_and_readmes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            iso_path = tmp_path / "project-poiema-alpha-4.iso"
            checksum_path = tmp_path / "project-poiema-alpha-4.iso-CHECKSUM"
            stage_dir = tmp_path / "stage"

            payload = b"project-poiema-synthetic-iso-payload\n" * 64
            iso_path.write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()
            checksum_path.write_text(f"{digest}  project-poiema-alpha-4.iso\n", encoding="utf-8")

            result = subprocess.run(
                [
                    str(PUBLISH_SCRIPT),
                    "--iso",
                    str(iso_path),
                    "--checksum",
                    str(checksum_path),
                    "--release-tag",
                    "alpha-4",
                    "--image-ref",
                    "ghcr.io/john-poiema/project-poiema:latest",
                    "--dry-run",
                    str(stage_dir),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, f"Dry-run failed: {result.stderr}\n{result.stdout}")

            top_readme = stage_dir / "README.md"
            rel_readme = stage_dir / "alpha-4" / "README.md"
            staged_iso = stage_dir / "alpha-4" / "project-poiema-alpha-4.iso"
            staged_sum = stage_dir / "alpha-4" / "project-poiema-alpha-4.iso-CHECKSUM"

            self.assertTrue(top_readme.is_file())
            self.assertTrue(rel_readme.is_file())
            self.assertTrue(staged_iso.is_symlink())
            self.assertTrue(staged_sum.is_symlink())
            self.assertEqual(staged_iso.resolve(), iso_path.resolve())

            expected_url = (
                "https://sourceforge.net/projects/project-poiema/files/alpha-4/"
                "project-poiema-alpha-4.iso/download"
            )
            top_text = top_readme.read_text(encoding="utf-8")
            rel_text = rel_readme.read_text(encoding="utf-8")
            self.assertIn(expected_url, top_text)
            self.assertIn(digest, top_text)
            self.assertIn(expected_url, rel_text)
            self.assertIn(digest, rel_text)
            self.assertIn("Greenboot", rel_text)
            self.assertIn("Cosign", rel_text)

    def test_publish_script_rejects_checksum_mismatch_and_bad_tags(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            iso_path = tmp_path / "project-poiema-alpha-4.iso"
            checksum_path = tmp_path / "project-poiema-alpha-4.iso-CHECKSUM"
            stage_dir = tmp_path / "stage"

            iso_path.write_bytes(b"real-iso-bytes")
            checksum_path.write_text(f"{'0' * 64}  project-poiema-alpha-4.iso\n", encoding="utf-8")

            bad_sum = subprocess.run(
                [
                    str(PUBLISH_SCRIPT),
                    "--iso",
                    str(iso_path),
                    "--checksum",
                    str(checksum_path),
                    "--release-tag",
                    "alpha-4",
                    "--dry-run",
                    str(stage_dir),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(bad_sum.returncode, 0)
            self.assertIn("SHA-256 mismatch", bad_sum.stderr)

            bad_tag = subprocess.run(
                [
                    str(PUBLISH_SCRIPT),
                    "--iso",
                    str(iso_path),
                    "--checksum",
                    str(checksum_path),
                    "--release-tag",
                    "../escape",
                    "--dry-run",
                    str(stage_dir),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(bad_tag.returncode, 0)
            self.assertIn("Invalid --release-tag", bad_tag.stderr)

    def test_publish_sourceforge_workflow_is_valid_yaml_and_bash(self):
        workflow = yaml.safe_load(WORKFLOW_SF.read_text(encoding="utf-8"))
        self.assertIn("jobs", workflow)
        self.assertIn("publish-sourceforge", workflow["jobs"])
        steps = workflow["jobs"]["publish-sourceforge"]["steps"]
        joined_runs = "\n".join(s.get("run", "") for s in steps)
        self.assertIn("./iso/publish-sourceforge.sh", joined_runs)
        self.assertIn("sha256sum -c", joined_runs)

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
                f"Bash syntax error in publish-sourceforge.yml step '{step['name']}': {result.stderr}",
            )

    def test_build_iso_workflow_wires_sourceforge_gracefully(self):
        workflow = yaml.safe_load(WORKFLOW_ISO.read_text(encoding="utf-8"))
        # PyYAML parses top-level `on:` as boolean True in YAML 1.1
        on_section = workflow.get("on") or workflow.get(True)
        inputs = on_section["workflow_dispatch"]["inputs"]
        self.assertIn("publish_sourceforge", inputs)

        steps = workflow["jobs"]["build-iso"]["steps"]
        sf_step = next(s for s in steps if s.get("id") == "sourceforge")
        self.assertIn("inputs.draft_only != true", sf_step["if"], "Draft ISO builds must not upload publicly to SourceForge")
        self.assertIn("./iso/publish-sourceforge.sh", sf_step["run"])
        self.assertIn("skipping SourceForge", sf_step["run"])

        # SourceForge upload should happen before Prepare Release Assets so GitHub Release notes link to it
        sf_idx = next(i for i, s in enumerate(steps) if s.get("id") == "sourceforge")
        prep_idx = next(i for i, s in enumerate(steps) if "Prepare Release Assets" in s["name"])
        self.assertLess(sf_idx, prep_idx)

    def test_publish_script_pins_sourceforge_ssh_host_keys(self):
        script_text = PUBLISH_SCRIPT.read_text(encoding="utf-8")
        self.assertNotIn("ssh-keyscan", script_text, "publish-sourceforge.sh must not trust SSH keys via runtime ssh-keyscan")
        self.assertIn("sourceforge_known_hosts", script_text)
        self.assertIn("GlobalKnownHostsFile=/dev/null", script_text)
        self.assertIn("StrictHostKeyChecking=yes", script_text)

        known_hosts = REPO_ROOT / "iso" / "sourceforge_known_hosts"
        self.assertTrue(known_hosts.is_file(), "iso/sourceforge_known_hosts must exist")
        fp = subprocess.run(
            ["ssh-keygen", "-lf", str(known_hosts), "-E", "sha256"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(fp.returncode, 0, f"Invalid pinned known_hosts: {fp.stderr}")
        self.assertIn("SHA256:209BDmH3jsRyO9UeGPPgLWPSegKmYCBIya0nR/AWWCY", fp.stdout)
        self.assertIn("SHA256:QAAxYkf0iI/tc9oGa0xSsVOAzJBZstcO8HqGKfjpxcY", fp.stdout)
        self.assertIn("SHA256:xB2rnn0NUjZ/E0IXQp4gyPqc7U7gjcw7G26RhkDyk90", fp.stdout)

    def test_sourceforge_docs_exist(self):
        text = DOCS_SF.read_text(encoding="utf-8")
        self.assertIn("SF_USERNAME", text)
        self.assertIn("SF_SSH_KEY", text)
        self.assertIn("https://sourceforge.net/p/project-poiema", text)


if __name__ == "__main__":
    unittest.main()
