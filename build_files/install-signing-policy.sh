#!/usr/bin/env bash
# Configure container image signature verification for Project Poiema.
#
# Preserves all upstream Fedora trust rules by patching /etc/containers/policy.json
# in place when present, or seeding it from the vendor policy under /usr before
# adding the sigstoreSigned scope for ghcr.io/john-poiema/project-poiema.

set -euo pipefail

POLICY_PATH="${POLICY_PATH:-/etc/containers/policy.json}"
KEY_PATH="${KEY_PATH:-/usr/lib/pki/containers/project-poiema.pub}"
REGISTRIES_CFG="${REGISTRIES_CFG:-/etc/containers/registries.d/project-poiema.yaml}"
IMAGE_SCOPE="${IMAGE_SCOPE:-ghcr.io/john-poiema/project-poiema}"
VENDOR_POLICY_PATHS="${VENDOR_POLICY_PATHS:-/usr/share/containers/policy.json:/usr/etc/containers/policy.json}"

if [[ ! -s "${KEY_PATH}" ]]; then
  echo "ERROR: Missing Cosign public key at ${KEY_PATH}" >&2
  exit 1
fi

if [[ ! -s "${REGISTRIES_CFG}" ]]; then
  echo "ERROR: Missing sigstore registries.d config at ${REGISTRIES_CFG}" >&2
  exit 1
fi

mkdir -p "$(dirname "${POLICY_PATH}")"

if [[ ! -s "${POLICY_PATH}" ]]; then
  IFS=':' read -r -a vendor_candidates <<< "${VENDOR_POLICY_PATHS}"
  for candidate in "${vendor_candidates[@]}"; do
    if [[ -n "${candidate}" && -s "${candidate}" ]]; then
      cp "${candidate}" "${POLICY_PATH}"
      echo "Seeded ${POLICY_PATH} from vendor policy ${candidate}."
      break
    fi
  done
fi

python3 - "${POLICY_PATH}" "${KEY_PATH}" "${IMAGE_SCOPE}" <<'PY'
import json
import sys
from pathlib import Path

policy_path = Path(sys.argv[1])
key_path = sys.argv[2]
scope = sys.argv[3]

if policy_path.is_file() and policy_path.stat().st_size > 0:
    policy = json.loads(policy_path.read_text(encoding="utf-8"))
else:
    policy = {
        "default": [{"type": "reject"}],
        "transports": {},
    }

# bootc with --enforce-container-sigpolicy refuses any policy.json whose
# top-level default is `insecureAcceptAnything` (ostree-ext
# `container_policy_is_default_insecure`). Require `reject` at the top level
# and keep explicit per-transport fallbacks for non-Poiema containers so
# Podman/Distrobox continue to work normally while Project Poiema images are
# strictly Cosign-verified.
policy["default"] = [{"type": "reject"}]

transports = policy.setdefault("transports", {})
docker_transports = transports.setdefault("docker", {})
docker_transports.setdefault("", [{"type": "insecureAcceptAnything"}])
docker_transports[scope] = [
    {
        "type": "sigstoreSigned",
        "keyPath": key_path,
        "signedIdentity": {
            "type": "matchRepository",
        },
    }
]
for local_transport in (
    "docker-daemon",
    "docker-archive",
    "containers-storage",
    "oci",
    "oci-archive",
    "dir",
):
    transports.setdefault(local_transport, {}).setdefault(
        "", [{"type": "insecureAcceptAnything"}]
    )

policy_path.write_text(json.dumps(policy, indent=2) + "\n", encoding="utf-8")

# Verify the written policy parses cleanly and satisfies bootc sigpolicy + rechunk checks
verified = json.loads(policy_path.read_text(encoding="utf-8"))
assert verified["default"] == [{"type": "reject"}], f"unexpected default: {verified['default']}"
assert verified["transports"]["oci"][""] == [{"type": "insecureAcceptAnything"}]
rule = verified["transports"]["docker"][scope][0]
assert rule["type"] == "sigstoreSigned"
assert rule["keyPath"] == key_path
assert rule["signedIdentity"]["type"] == "matchRepository"
PY

echo "Configured Cosign signature verification for ${IMAGE_SCOPE} using ${KEY_PATH}."
