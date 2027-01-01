#!/usr/bin/env bash
# Publish a single unsplit Project Poiema ISO, checksum, and Files README.md
# to SourceForge FRS (https://sourceforge.net/projects/project-poiema/files/).
#
# Required environment variables (unless --dry-run is used):
#   SF_USERNAME   SourceForge username with release permissions
#   SF_SSH_KEY    Private SSH key whose public key is added in SourceForge Account Settings
#
# Optional environment variables:
#   SF_API_KEY    SourceForge Releases API key (used with --set-default to mark the
#                 uploaded ISO as the default download button across platforms)

set -euo pipefail

SF_PROJECT="project-poiema"
ISO_PATH=""
CHECKSUM_PATH=""
RELEASE_TAG=""
IMAGE_REF="ghcr.io/john-poiema/project-poiema:latest"
SET_DEFAULT="false"
DRY_RUN_DIR=""

usage() {
  cat <<'EOF'
Usage: publish-sourceforge.sh --iso <path> --checksum <path> --release-tag <tag> [options]

Options:
  --iso <path>           Path to the single unsplit .iso file
  --checksum <path>      Path to the SHA-256 checksum file matching the ISO
  --release-tag <tag>    Release folder name on SourceForge (e.g., alpha-7)
  --image-ref <ref>      OCI image reference documented in README.md
  --project <slug>       SourceForge project unix name (default: project-poiema)
  --set-default          Mark uploaded ISO as SourceForge Default Download (requires SF_API_KEY)
  --dry-run <dir>        Stage files and generated READMEs into <dir> without uploading
  -h, --help             Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --iso)
      ISO_PATH="${2:-}"
      shift 2
      ;;
    --checksum)
      CHECKSUM_PATH="${2:-}"
      shift 2
      ;;
    --release-tag)
      RELEASE_TAG="${2:-}"
      shift 2
      ;;
    --image-ref)
      IMAGE_REF="${2:-}"
      shift 2
      ;;
    --project)
      SF_PROJECT="${2:-}"
      shift 2
      ;;
    --set-default)
      SET_DEFAULT="true"
      shift
      ;;
    --dry-run)
      DRY_RUN_DIR="${2:-}"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "ERROR: Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ -z "${ISO_PATH}" || -z "${CHECKSUM_PATH}" || -z "${RELEASE_TAG}" ]]; then
  echo "ERROR: --iso, --checksum, and --release-tag are required." >&2
  usage >&2
  exit 1
fi

if [[ ! "${RELEASE_TAG}" =~ ^[A-Za-z0-9._-]+$ ]]; then
  echo "ERROR: Invalid --release-tag '${RELEASE_TAG}'. Use only letters, digits, '.', '_', or '-'." >&2
  exit 1
fi

if [[ ! "${SF_PROJECT}" =~ ^[a-z0-9-]+$ ]]; then
  echo "ERROR: Invalid --project '${SF_PROJECT}'." >&2
  exit 1
fi

if [[ ! -f "${ISO_PATH}" ]]; then
  echo "ERROR: ISO file not found: ${ISO_PATH}" >&2
  exit 1
fi

if [[ ! -f "${CHECKSUM_PATH}" ]]; then
  echo "ERROR: Checksum file not found: ${CHECKSUM_PATH}" >&2
  exit 1
fi

ISO_ABS="$(realpath "${ISO_PATH}")"
CHECKSUM_ABS="$(realpath "${CHECKSUM_PATH}")"
ISO_NAME="$(basename "${ISO_ABS}")"
CHECKSUM_NAME="$(basename "${CHECKSUM_ABS}")"

EXPECTED_SHA="$(awk 'NR==1 {print $1}' "${CHECKSUM_ABS}")"
if [[ ! "${EXPECTED_SHA}" =~ ^[0-9a-fA-F]{64}$ ]]; then
  echo "ERROR: Could not parse valid SHA-256 hash from ${CHECKSUM_ABS}" >&2
  exit 1
fi

ACTUAL_SHA="$(sha256sum "${ISO_ABS}" | awk '{print $1}')"
if [[ "${ACTUAL_SHA,,}" != "${EXPECTED_SHA,,}" ]]; then
  echo "ERROR: SHA-256 mismatch for ${ISO_NAME} (expected ${EXPECTED_SHA}, got ${ACTUAL_SHA})" >&2
  exit 1
fi

FILE_SIZE="$(stat -c%s "${ISO_ABS}")"
HUMAN_SIZE="$(numfmt --to=iec-i --suffix=B "${FILE_SIZE}")"
SF_FILES_BASE="https://sourceforge.net/projects/${SF_PROJECT}/files"
SF_DOWNLOAD_URL="${SF_FILES_BASE}/${RELEASE_TAG}/${ISO_NAME}/download"
SF_CHECKSUM_URL="${SF_FILES_BASE}/${RELEASE_TAG}/${CHECKSUM_NAME}/download"
GH_RELEASE_URL="https://github.com/john-poiema/project-poiema/releases/tag/${RELEASE_TAG}"

WORK_DIR=""
cleanup() {
  if [[ -n "${WORK_DIR}" && -d "${WORK_DIR}" ]]; then
    rm -rf "${WORK_DIR}"
  fi
}
trap cleanup EXIT

if [[ -n "${DRY_RUN_DIR}" ]]; then
  mkdir -p "${DRY_RUN_DIR}"
  STAGE_DIR="${DRY_RUN_DIR}"
else
  WORK_DIR="$(mktemp -d)"
  STAGE_DIR="${WORK_DIR}/stage"
  mkdir -p "${STAGE_DIR}"
fi

RELEASE_STAGE="${STAGE_DIR}/${RELEASE_TAG}"
mkdir -p "${RELEASE_STAGE}"

# Symlink large ISO into the staging tree so rsync --copy-links avoids duplicating multi-GiB files on disk.
ln -sfn "${ISO_ABS}" "${RELEASE_STAGE}/${ISO_NAME}"
ln -sfn "${CHECKSUM_ABS}" "${RELEASE_STAGE}/${CHECKSUM_NAME}"

cat > "${RELEASE_STAGE}/README.md" <<EOF
# Project Poiema ${RELEASE_TAG} — Live Installable ISO

**Create • Explore • Belong**

Project Poiema is an approachable, immutable Linux desktop built on **Fedora COSMIC Atomic (Fedora 45)** — designed for seniors, non-technical family members, and everyday users who want a calm, readable, resilient computer.

## Download

- **Single ISO (${HUMAN_SIZE})**: [${ISO_NAME}](${SF_DOWNLOAD_URL})
- **SHA-256 Checksum**: [${CHECKSUM_NAME}](${SF_CHECKSUM_URL})
- **SHA-256**: \`${ACTUAL_SHA}\`
- **Container Image**: \`${IMAGE_REF}\`
- **GitHub Release Notes**: [${GH_RELEASE_URL}](${GH_RELEASE_URL})

## Verify Your Download

**Linux / macOS:**
\`\`\`bash
sha256sum -c ${CHECKSUM_NAME}
\`\`\`

**Windows (PowerShell):**
\`\`\`powershell
Get-FileHash ${ISO_NAME} -Algorithm SHA256
\`\`\`

Confirm the output matches \`${ACTUAL_SHA}\`.

## Write to USB & Install

1. Write \`${ISO_NAME}\` to an 8 GB+ USB drive using **Fedora Media Writer**, **balenaEtcher**, or **Rufus** (DD Image mode).
2. Boot your computer from the USB drive (UEFI) to try the live COSMIC desktop safely without changing your hard drive.
3. Connect to Wi-Fi or Ethernet, then click **Install Project Poiema** to launch the guided installer.

## Key Features

- **Automatic Rollbacks (Greenboot)** — automatically rolls back after 3 failed boots if an update ever prevents the login screen from starting.
- **Verified Updates (Cosign)** — ships signature verification policy by default so every update is cryptographically verified.
- **Easy Read & Familiar Layouts** — switch anytime between Easy Read, Breeze (Windows-like), Ember (Ubuntu-like), and Horizon (macOS-like).
- **Unified Poiema Home Menu & Welcome** — open Files, Settings, your installed apps, curated everyday apps, and website apps from one calm Start-Menu popup (with **Poiema App Store** for everything else), without touching a terminal.

Source code, issue tracker, and full documentation: https://github.com/john-poiema/project-poiema
EOF

cat > "${STAGE_DIR}/README.md" <<EOF
# Project Poiema — Official ISO Downloads

**Create • Explore • Belong**

Project Poiema is a calm, readable, unbreakable Linux desktop built on **Fedora COSMIC Atomic** — made for seniors, non-technical family members, and everyday users.

## Latest Release: ${RELEASE_TAG}

- **Download Live Installable ISO (${HUMAN_SIZE})**: [${ISO_NAME}](${SF_DOWNLOAD_URL})
- **Verify SHA-256**: \`${ACTUAL_SHA}\` ([${CHECKSUM_NAME}](${SF_CHECKSUM_URL}))
- **Release Notes & Source Code**: [GitHub Releases (${RELEASE_TAG})](${GH_RELEASE_URL})

## Quick Start

1. Download **${ISO_NAME}** (a single, ready-to-flash ISO — no file reassembly required).
2. Write it to an 8 GB+ USB drive with **Fedora Media Writer**, **balenaEtcher**, or **Rufus** (DD Image mode).
3. Boot from USB to try Project Poiema live, then click **Install Project Poiema** whenever you're ready.

## Links

- **GitHub Repository & Docs**: https://github.com/john-poiema/project-poiema
- **Installable ISO Guide**: https://github.com/john-poiema/project-poiema/blob/main/docs/installable-iso.md
- **Issue Tracker**: https://github.com/john-poiema/project-poiema/issues
EOF

if [[ -n "${DRY_RUN_DIR}" ]]; then
  echo "Dry-run complete. Staged SourceForge files in: ${STAGE_DIR}"
  echo "Expected download URL: ${SF_DOWNLOAD_URL}"
  exit 0
fi

if [[ -z "${SF_USERNAME:-}" || -z "${SF_SSH_KEY:-}" ]]; then
  echo "ERROR: SF_USERNAME and SF_SSH_KEY environment variables are required to upload to SourceForge." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PINNED_KNOWN_HOSTS="${SF_KNOWN_HOSTS_FILE:-${SCRIPT_DIR}/sourceforge_known_hosts}"
if [[ ! -s "${PINNED_KNOWN_HOSTS}" ]]; then
  echo "ERROR: Missing pinned SourceForge SSH known_hosts file at ${PINNED_KNOWN_HOSTS}" >&2
  exit 1
fi

SSH_DIR="${WORK_DIR}/ssh"
mkdir -p "${SSH_DIR}"
chmod 700 "${SSH_DIR}"

SSH_KEY_FILE="${SSH_DIR}/id_sourceforge"
KNOWN_HOSTS_FILE="${SSH_DIR}/known_hosts"

printf '%s\n' "${SF_SSH_KEY}" > "${SSH_KEY_FILE}"
chmod 600 "${SSH_KEY_FILE}"
cp "${PINNED_KNOWN_HOSTS}" "${KNOWN_HOSTS_FILE}"
chmod 600 "${KNOWN_HOSTS_FILE}"

echo "Uploading ${ISO_NAME} (${HUMAN_SIZE}), ${CHECKSUM_NAME}, and README.md to SourceForge project '${SF_PROJECT}' (pinned SSH host keys)..."
rsync -av --partial --stats --copy-links \
  -e "ssh -i ${SSH_KEY_FILE} -o UserKnownHostsFile=${KNOWN_HOSTS_FILE} -o GlobalKnownHostsFile=/dev/null -o StrictHostKeyChecking=yes -o BatchMode=yes -o IdentitiesOnly=yes" \
  "${STAGE_DIR}/" \
  "${SF_USERNAME}@frs.sourceforge.net:/home/frs/project/${SF_PROJECT}/"

echo "Uploaded successfully: ${SF_DOWNLOAD_URL}"

if [[ "${SET_DEFAULT}" == "true" ]]; then
  if [[ -z "${SF_API_KEY:-}" ]]; then
    echo "NOTE: SF_API_KEY not set; skipping automatic SourceForge Default Download update."
    echo "You can mark ${RELEASE_TAG}/${ISO_NAME} as the default download via the SourceForge Files UI or by adding SF_API_KEY."
  else
    API_URL="${SF_FILES_BASE}/${RELEASE_TAG}/${ISO_NAME}"
    echo "Setting ${RELEASE_TAG}/${ISO_NAME} as SourceForge default download via Release API..."
    SET_OK="false"
    for attempt in 1 2 3; do
      RESPONSE="$(curl -sS -H "Accept: application/json" -X PUT \
        -d "default=windows&default=mac&default=linux&default=bsd&default=solaris&default=others" \
        --data-urlencode "download_label=Download Project Poiema ${RELEASE_TAG} ISO" \
        --data-urlencode "api_key=${SF_API_KEY}" \
        "${API_URL}" || true)"
      if echo "${RESPONSE}" | grep -q '"result"'; then
        echo "SourceForge default download updated for ${RELEASE_TAG}/${ISO_NAME}."
        SET_OK="true"
        break
      fi
      echo "Attempt ${attempt}/3 did not confirm default download yet (response: ${RESPONSE}); retrying in 10s..." >&2
      sleep 10
    done
    if [[ "${SET_OK}" != "true" ]]; then
      echo "::warning::ISO uploaded to ${SF_DOWNLOAD_URL}, but setting it as Default Download via SourceForge API did not succeed. You can mark it manually in the SourceForge Files UI."
    fi
  fi
fi
