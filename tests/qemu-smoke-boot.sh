#!/usr/bin/env bash
# Boot a Project Poiema qcow2 image in headless UEFI QEMU and wait for a
# healthy boot milestone on the serial console.
#
# Usage:
#   ./tests/qemu-smoke-boot.sh --disk output/qcow2/disk.qcow2 --log serial.log [--timeout 900]
#
# Writes `passed=true|false` to $GITHUB_OUTPUT when set.

set -euo pipefail

DISK=""
LOG="serial.log"
TIMEOUT=900
MEM=4096
CPUS=2
OK_REGEX='Started.*cosmic-greeter\.service|Started.*greetd\.service|Reached target graphical\.target|Reached target multi-user\.target|poiema login:'
FAIL_REGEX='Kernel panic - not syncing|Entering emergency mode|You are in emergency mode|Failed to switch root|dracut-initqueue.*Warning: Could not boot'

while [[ $# -gt 0 ]]; do
  case "$1" in
    --disk)       DISK="$2"; shift 2 ;;
    --log)        LOG="$2"; shift 2 ;;
    --timeout)    TIMEOUT="$2"; shift 2 ;;
    --mem)        MEM="$2"; shift 2 ;;
    --cpus)       CPUS="$2"; shift 2 ;;
    --ok-regex)   OK_REGEX="$2"; shift 2 ;;
    --fail-regex) FAIL_REGEX="$2"; shift 2 ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z "${DISK}" || ! -f "${DISK}" ]]; then
  echo "Usage: $0 --disk <path/to/disk.qcow2> [--log serial.log] [--timeout 900]" >&2
  exit 2
fi

emit_output() {
  if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
    echo "$1" >> "${GITHUB_OUTPUT}"
  fi
}

# Locate OVMF UEFI firmware (Ubuntu 24.04/26.04 4M images first)
OVMF_CODE=""
for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
  if [[ -f "${candidate}" ]]; then
    OVMF_CODE="${candidate}"
    break
  fi
done

OVMF_VARS_SRC=""
for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
  if [[ -f "${candidate}" ]]; then
    OVMF_VARS_SRC="${candidate}"
    break
  fi
done

if [[ -z "${OVMF_CODE}" || -z "${OVMF_VARS_SRC}" ]]; then
  echo "ERROR: OVMF UEFI firmware not found under /usr/share/OVMF/" >&2
  ls -la /usr/share/OVMF/ >&2 || true
  emit_output "passed=false"
  exit 1
fi

WORK_DIR="$(mktemp -d)"
OVMF_VARS="${WORK_DIR}/ovmf_vars.fd"
PID_FILE="${WORK_DIR}/qemu.pid"
cp "${OVMF_VARS_SRC}" "${OVMF_VARS}"
chmod 0644 "${OVMF_VARS}"

cleanup() {
  if [[ -f "${PID_FILE}" ]]; then
    local qpid
    qpid="$(cat "${PID_FILE}" 2>/dev/null || true)"
    if [[ -n "${qpid}" ]] && kill -0 "${qpid}" 2>/dev/null; then
      kill "${qpid}" 2>/dev/null || true
      sleep 2
      kill -9 "${qpid}" 2>/dev/null || true
    fi
  fi
  rm -rf "${WORK_DIR}"
}
trap cleanup EXIT

: > "${LOG}"

ACCEL_ARGS=(-accel tcg)
CPU_ARG="max"
if [[ -r /dev/kvm && -w /dev/kvm ]]; then
  ACCEL_ARGS=(-enable-kvm)
  CPU_ARG="host"
  echo "KVM acceleration enabled (/dev/kvm)."
else
  echo "WARNING: /dev/kvm unavailable; falling back to TCG software emulation."
fi

echo "Starting UEFI QEMU smoke boot for ${DISK} (timeout=${TIMEOUT}s)..."
qemu-system-x86_64 \
  -machine q35 \
  "${ACCEL_ARGS[@]}" \
  -cpu "${CPU_ARG}" \
  -smp "${CPUS}" \
  -m "${MEM}" \
  -drive "if=pflash,format=raw,readonly=on,file=${OVMF_CODE}" \
  -drive "if=pflash,format=raw,file=${OVMF_VARS}" \
  -drive "file=${DISK},format=qcow2,if=virtio" \
  -device virtio-vga \
  -display none \
  -serial "file:${LOG}" \
  -netdev user,id=net0 \
  -device virtio-net-pci,netdev=net0 \
  -no-reboot \
  -daemonize \
  -pidfile "${PID_FILE}"

QEMU_PID="$(cat "${PID_FILE}")"
echo "QEMU running (PID ${QEMU_PID}); watching ${LOG}..."

START_TS="$(date +%s)"
while true; do
  if grep -Eq "${OK_REGEX}" "${LOG}"; then
    MATCH="$(grep -Eo "${OK_REGEX}" "${LOG}" | head -n 1)"
    ELAPSED="$(( $(date +%s) - START_TS ))"
    echo "PASS: Project Poiema booted cleanly in ${ELAPSED}s (matched: ${MATCH})."
    emit_output "passed=true"
    exit 0
  fi

  if grep -Eq "${FAIL_REGEX}" "${LOG}"; then
    FAIL_LINE="$(grep -E "${FAIL_REGEX}" "${LOG}" | head -n 1)"
    echo "FAIL: Boot failure detected: ${FAIL_LINE}" >&2
    tail -n 60 "${LOG}" >&2 || true
    emit_output "passed=false"
    exit 1
  fi

  if ! kill -0 "${QEMU_PID}" 2>/dev/null; then
    echo "FAIL: QEMU exited unexpectedly before reaching healthy boot marker." >&2
    tail -n 60 "${LOG}" >&2 || true
    emit_output "passed=false"
    exit 1
  fi

  ELAPSED="$(( $(date +%s) - START_TS ))"
  if (( ELAPSED >= TIMEOUT )); then
    echo "FAIL: Timed out after ${TIMEOUT}s waiting for Project Poiema to boot." >&2
    tail -n 80 "${LOG}" >&2 || true
    emit_output "passed=false"
    exit 1
  fi

  sleep 5
done
