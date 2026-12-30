#!/usr/bin/env bash
# Configure container image signature verification for Project Poiema.
#
# Patches the existing /etc/containers/policy.json in place rather than
# replacing it so all upstream Fedora trust rules are preserved, while
# requiring ghcr.io/john-poiema/project-poiema pulls to verify against
# /usr/lib/pki/containers/project-poiema.pub (copied from repo cosign.pub).

set -euo pipefail

POLICY_PATH="${POLICY_PATH:-/etc/containers/policy.json}"
KEY_PATH="${KEY_PATH:-/usr/lib/pki/containers/project-poiema.pub}"
REGISTRIES_CFG="${REGISTRIES_CFG:-/etc/containers/registries.d/project-poiema.yaml}"
IMAGE_SCOPE="${IMAGE_SCOPE:-ghcr.io/john-poiema/project-poiema}"

if [[ ! -s "${KEY_PATH}" ]]; then
  echo "ERROR: Missing Cosign public key at ${KEY_PATH}" >&2
  exit 1
fi

if [[ ! -s "${REGISTRIES_CFG}" ]]; then
  echo "ERROR: Missing sigstore registries.d config at ${REGISTRIES_CFG}" >&2
  exit 1
fi

if [[ ! -s "${POLICY_PATH}" ]]; then
  echo "ERROR: Missing base container policy at ${POLICY_PATH}" >&2
  exit 1
fi

python3 - "${POLICY_PATH}" "${KEY_PATH}" "${IMAGE_SCOPE}" <<'PY'
import json
import sys
from pathlib import Path

policy_path = Path(sys.argv[1])
key_path = sys.argv[2]
scope = sys.argv[3]

policy = json.loads(policy_path.read_text(encoding="utf-8"))
docker_transports = policy.setdefault("transports", {}).setdefault("docker", {})
docker_transports[scope] = [
    {
        "type": "sigstoreSigned",
        "keyPath": key_path,
        "signedIdentity": {
            "type": "matchRepository",
        },
    }
]

policy_path.write_text(json.dumps(policy, indent=2) + "\n", encoding="utf-8")

# Verify the written policy parses cleanly and carries the expected rule
verified = json.loads(policy_path.read_text(encoding="utf-8"))
rule = verified["transports"]["docker"][scope][0]
assert rule["type"] == "sigstoreSigned"
assert rule["keyPath"] == key_path
assert rule["signedIdentity"]["type"] == "matchRepository"
PY

echo "Configured Cosign signature verification for ${IMAGE_SCOPE} using ${KEY_PATH}."
