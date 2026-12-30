#!/usr/bin/env bash
# In-image verification gate for the built Project Poiema bootc container image.
# Runs BEFORE pushing :candidate so broken images never reach GHCR.
#
# Usage:
#   ./tests/verify-image.sh <container-image-ref>

set -euo pipefail

IMAGE_REF="${1:-localhost/project-poiema:latest}"

echo "Verifying built Project Poiema image: ${IMAGE_REF}"

podman run --rm --entrypoint /usr/bin/bash "${IMAGE_REF}" -euo pipefail -c '
  echo "1. Checking OS branding (/usr/lib/os-release)..."
  source /usr/lib/os-release
  [[ "${ID:-}" == "poiema" ]] || { echo "ERROR: Expected ID=poiema, got ${ID:-unset}" >&2; exit 1; }
  [[ "${NAME:-}" == "Project Poiema" ]] || { echo "ERROR: Expected NAME=\"Project Poiema\", got ${NAME:-unset}" >&2; exit 1; }

  echo "2. Checking Project Poiema executables..."
  for bin in \
    /usr/bin/poiema-app-hub \
    /usr/bin/poiema-easy-bar \
    /usr/bin/poiema-home \
    /usr/bin/poiema-layout-picker \
    /usr/bin/poiema-welcome \
    /usr/bin/poiema-contrast \
    /usr/bin/poiema-update-notify; do
    [[ -x "${bin}" ]] || { echo "ERROR: Missing executable ${bin}" >&2; exit 1; }
  done
  [[ -s /etc/skel/.config/autostart/poiema-easy-bar.desktop ]] || { echo "ERROR: Missing /etc/skel/.config/autostart/poiema-easy-bar.desktop for default Easy Read layout" >&2; exit 1; }

  echo "3. Checking Cosign trust policy and public key..."
  [[ -s /usr/lib/pki/containers/project-poiema.pub ]] || { echo "ERROR: Missing Cosign public key" >&2; exit 1; }
  [[ -s /etc/containers/registries.d/project-poiema.yaml ]] || { echo "ERROR: Missing registries.d drop-in" >&2; exit 1; }
  [[ -s /etc/containers/policy.json ]] || { echo "ERROR: Missing /etc/containers/policy.json" >&2; exit 1; }
  python3 - <<PY
import json
policy = json.load(open("/etc/containers/policy.json", encoding="utf-8"))
rules = policy["transports"]["docker"]["ghcr.io/john-poiema/project-poiema"]
assert rules[0]["type"] == "sigstoreSigned", f"unexpected rule: {rules}"
assert rules[0]["keyPath"] == "/usr/lib/pki/containers/project-poiema.pub"
assert rules[0]["signedIdentity"]["type"] == "matchRepository"
PY

  echo "4. Checking zero Live ISO leakage into base OS image..."
  if grep -q "^liveuser:" /etc/passwd; then
    echo "ERROR: liveuser must not exist in the base OS image" >&2
    exit 1
  fi
  if grep -rn "liveuser" /etc/greetd/ /etc/sudoers.d/ 2>/dev/null; then
    echo "ERROR: liveuser autologin or sudoers leaked into the base OS image" >&2
    exit 1
  fi
  if [[ -f /usr/lib/bootc-image-builder/iso.yaml ]]; then
    echo "ERROR: iso.yaml must not exist in the base OS image" >&2
    exit 1
  fi

  echo "5. Checking single kernel and initramfs..."
  mapfile -t kernels < <(find /usr/lib/modules -mindepth 1 -maxdepth 1 -type d | sort)
  [[ "${#kernels[@]}" -eq 1 ]] || { echo "ERROR: Expected 1 kernel dir, found ${#kernels[@]}" >&2; exit 1; }
  [[ -s "${kernels[0]}/vmlinuz" ]] || { echo "ERROR: Missing vmlinuz in ${kernels[0]}" >&2; exit 1; }
  [[ -s "${kernels[0]}/initramfs.img" ]] || { echo "ERROR: Missing initramfs.img in ${kernels[0]}" >&2; exit 1; }

  echo "6. Checking key systemd units..."
  for unit in poiema-contrast.service poiema-update-notify.timer; do
    systemctl --global is-enabled "${unit}" >/dev/null || { echo "ERROR: Global user unit not enabled: ${unit}" >&2; exit 1; }
  done
  if ! systemctl list-unit-files cosmic-greeter.service greetd.service 2>/dev/null | grep -Eq "cosmic-greeter\.service|greetd\.service"; then
    echo "ERROR: Missing cosmic-greeter.service / greetd.service" >&2
    exit 1
  fi

  echo "All in-image verification checks passed."
'
