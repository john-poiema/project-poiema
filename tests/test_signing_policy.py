#!/usr/bin/env python3
"""Verification tests for Project Poiema's Cosign container signing policy."""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
COSIGN_PUB = REPO_ROOT / "cosign.pub"
CONTAINERFILE = REPO_ROOT / "Containerfile"
INSTALL_SCRIPT = REPO_ROOT / "build_files" / "install-signing-policy.sh"
REGISTRIES_YAML = (
    REPO_ROOT / "system_files" / "etc" / "containers" / "registries.d" / "project-poiema.yaml"
)
BUILD_WORKFLOW = REPO_ROOT / ".github" / "workflows" / "build.yml"
BOOTC_SWITCH_KS = (
    REPO_ROOT / "iso" / "anaconda" / "post-scripts" / "poiema-bootc-switch.ks.tmpl"
)

EXPECTED_SCOPE = "ghcr.io/john-poiema/project-poiema"
EXPECTED_KEY_PATH = "/usr/lib/pki/containers/project-poiema.pub"


class TestPoiemaSigningPolicy(unittest.TestCase):
    def test_cosign_public_key_is_valid_pem(self):
        text = COSIGN_PUB.read_text(encoding="utf-8").strip()
        self.assertTrue(text.startswith("-----BEGIN PUBLIC KEY-----"))
        self.assertTrue(text.endswith("-----END PUBLIC KEY-----"))

        result = subprocess.run(
            ["openssl", "pkey", "-pubin", "-in", str(COSIGN_PUB), "-noout"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, f"Invalid public key PEM: {result.stderr}")

    def test_registries_dropin_enables_sigstore_attachments(self):
        data = yaml.safe_load(REGISTRIES_YAML.read_text(encoding="utf-8"))
        self.assertIn("docker", data)
        self.assertIn(EXPECTED_SCOPE, data["docker"])
        self.assertIs(data["docker"][EXPECTED_SCOPE]["use-sigstore-attachments"], True)

    def test_install_script_syntax_and_in_place_policy_merge(self):
        syntax = subprocess.run(
            ["bash", "-n", str(INSTALL_SCRIPT)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(syntax.returncode, 0, f"Bash syntax error: {syntax.stderr}")

        base_policy = {
            "default": [{"type": "insecureAcceptAnything"}],
            "transports": {
                "docker": {
                    "registry.fedoraproject.org": [{"type": "insecureAcceptAnything"}],
                },
                "docker-daemon": {
                    "": [{"type": "insecureAcceptAnything"}],
                },
            },
        }

        with tempfile.TemporaryDirectory() as tmp:
            policy_file = Path(tmp) / "policy.json"
            policy_file.write_text(json.dumps(base_policy, indent=2) + "\n", encoding="utf-8")

            env = os.environ.copy()
            env["POLICY_PATH"] = str(policy_file)
            env["KEY_PATH"] = str(COSIGN_PUB)
            env["REGISTRIES_CFG"] = str(REGISTRIES_YAML)
            env["IMAGE_SCOPE"] = EXPECTED_SCOPE

            run = subprocess.run(
                [str(INSTALL_SCRIPT)],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(run.returncode, 0, f"install-signing-policy.sh failed: {run.stderr}")

            merged = json.loads(policy_file.read_text(encoding="utf-8"))
            # Top-level default must be `reject` so `bootc upgrade` with
            # `--enforce-container-sigpolicy` accepts the policy
            self.assertEqual(merged["default"], [{"type": "reject"}])
            # Upstream Fedora transport rules must remain untouched, with docker fallback
            self.assertEqual(
                merged["transports"]["docker"]["registry.fedoraproject.org"],
                base_policy["transports"]["docker"]["registry.fedoraproject.org"],
            )
            self.assertEqual(
                merged["transports"]["docker"][""],
                [{"type": "insecureAcceptAnything"}],
            )
            self.assertEqual(
                merged["transports"]["docker-daemon"],
                base_policy["transports"]["docker-daemon"],
            )
            for local_transport in ("oci", "oci-archive", "dir", "docker-archive", "containers-storage"):
                self.assertEqual(
                    merged["transports"][local_transport][""],
                    [{"type": "insecureAcceptAnything"}],
                )
            # Project Poiema scope must require sigstoreSigned with matchRepository
            poiema_rules = merged["transports"]["docker"][EXPECTED_SCOPE]
            self.assertEqual(len(poiema_rules), 1)
            self.assertEqual(poiema_rules[0]["type"], "sigstoreSigned")
            self.assertEqual(poiema_rules[0]["keyPath"], str(COSIGN_PUB))
            self.assertEqual(poiema_rules[0]["signedIdentity"], {"type": "matchRepository"})

    def test_install_script_seeds_from_vendor_policy_or_defaults(self):
        vendor_policy = {
            "default": [{"type": "insecureAcceptAnything"}],
            "transports": {
                "docker": {
                    "quay.io/fedora": [{"type": "insecureAcceptAnything"}],
                }
            },
        }
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            # Case 1: /etc/containers/policy.json missing, vendor policy present
            vendor_file = tmp_path / "vendor-policy.json"
            vendor_file.write_text(json.dumps(vendor_policy), encoding="utf-8")
            etc_policy = tmp_path / "etc" / "containers" / "policy.json"

            env = os.environ.copy()
            env["POLICY_PATH"] = str(etc_policy)
            env["KEY_PATH"] = str(COSIGN_PUB)
            env["REGISTRIES_CFG"] = str(REGISTRIES_YAML)
            env["IMAGE_SCOPE"] = EXPECTED_SCOPE
            env["VENDOR_POLICY_PATHS"] = str(vendor_file)

            run = subprocess.run([str(INSTALL_SCRIPT)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(run.returncode, 0, run.stderr)
            merged = json.loads(etc_policy.read_text(encoding="utf-8"))
            self.assertEqual(merged["default"], [{"type": "reject"}])
            self.assertIn("quay.io/fedora", merged["transports"]["docker"])
            self.assertEqual(merged["transports"]["docker"][EXPECTED_SCOPE][0]["type"], "sigstoreSigned")

            # Case 2: neither /etc nor vendor policy exists
            fresh_policy = tmp_path / "fresh" / "policy.json"
            env["POLICY_PATH"] = str(fresh_policy)
            env["VENDOR_POLICY_PATHS"] = str(tmp_path / "nonexistent.json")
            run2 = subprocess.run([str(INSTALL_SCRIPT)], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(run2.returncode, 0, run2.stderr)
            bootstrapped = json.loads(fresh_policy.read_text(encoding="utf-8"))
            self.assertEqual(bootstrapped["default"], [{"type": "reject"}])
            self.assertEqual(bootstrapped["transports"]["docker"][""], [{"type": "insecureAcceptAnything"}])
            self.assertEqual(bootstrapped["transports"]["docker"][EXPECTED_SCOPE][0]["type"], "sigstoreSigned")

    def test_containerfile_installs_key_and_runs_policy_script(self):
        text = CONTAINERFILE.read_text(encoding="utf-8")
        self.assertIn(f"COPY cosign.pub {EXPECTED_KEY_PATH}", text)
        self.assertIn("/ctx/install-signing-policy.sh", text)
        self.assertLess(
            text.index("/ctx/build.sh"),
            text.index("/ctx/install-signing-policy.sh"),
            "install-signing-policy.sh must run after build.sh copies system_files",
        )
        self.assertLess(
            text.index("/ctx/install-signing-policy.sh"),
            text.index("RUN bootc container lint"),
            "signing policy must be configured before bootc container lint",
        )

    def test_build_workflow_verifies_signature_against_cosign_pub(self):
        workflow = yaml.safe_load(BUILD_WORKFLOW.read_text(encoding="utf-8"))
        steps = workflow["jobs"]["build_push"]["steps"]
        sign_idx = next(i for i, s in enumerate(steps) if s.get("id") == "sign-image")
        verify_idx = next(i for i, s in enumerate(steps) if s.get("id") == "verify-image")
        self.assertGreater(verify_idx, sign_idx)

        verify_step = steps[verify_idx]
        self.assertEqual(verify_step["if"], steps[sign_idx]["if"])
        self.assertIn("cosign verify --key cosign.pub", verify_step["run"])

    def test_installer_enforces_container_sigpolicy(self):
        ks = BOOTC_SWITCH_KS.read_text(encoding="utf-8")
        self.assertIn("--enforce-container-sigpolicy", ks)
        self.assertIn("%post --nochroot --erroronfail", ks)
        self.assertIn("ostree-image-signed:registry:", ks)

        interactive_ks = (
            REPO_ROOT / "iso" / "anaconda" / "interactive-defaults.ks.tmpl"
        ).read_text(encoding="utf-8")
        self.assertNotIn(
            "--no-signature-verification",
            interactive_ks,
            "Kickstart must not skip signature verification on first install",
        )


if __name__ == "__main__":
    unittest.main()
