#!/usr/bin/env bash
# Boot a built Project Poiema Live ISO in headless UEFI QEMU and verify that:
#   1. UEFI shim/GRUB -> kernel -> dmsquash-live -> systemd boots cleanly.
#   2. File ownership is preserved (/home/liveuser and /var/lib/cosmic-greeter).
#   3. cosmic-greeter.service is active and liveuser's cosmic-comp Wayland session stays up.
#   4. The framebuffer renders a non-blank graphical desktop (via QMP screendump).
#
# Usage:
#   ./tests/qemu-smoke-live-iso.sh --iso output/project-poiema.iso \
#     --log live-smoke-serial.log --screenshot live-smoke-screen.png [--timeout 300]

set -euo pipefail

ISO=""
LOG="live-smoke-serial.log"
SCREENSHOT="live-smoke-screen.png"
TIMEOUT=300
MEM=4096
CPUS=2
MIN_COLORS=16

while [[ $# -gt 0 ]]; do
  case "$1" in
    --iso)        ISO="$2"; shift 2 ;;
    --log)        LOG="$2"; shift 2 ;;
    --screenshot) SCREENSHOT="$2"; shift 2 ;;
    --timeout)    TIMEOUT="$2"; shift 2 ;;
    --mem)        MEM="$2"; shift 2 ;;
    --cpus)       CPUS="$2"; shift 2 ;;
    --min-colors) MIN_COLORS="$2"; shift 2 ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z "${ISO}" || ! -f "${ISO}" ]]; then
  echo "Usage: $0 --iso <path/to/live.iso> [--log serial.log] [--screenshot screen.png]" >&2
  exit 2
fi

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
  exit 1
fi

WORK_DIR="$(mktemp -d)"
OVMF_VARS="${WORK_DIR}/ovmf_vars.fd"
PID_FILE="${WORK_DIR}/qemu.pid"
QMP_SOCK="${WORK_DIR}/qmp.sock"
PPM_FILE="${WORK_DIR}/screen.ppm"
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

capture_screenshot() {
  if [[ ! -S "${QMP_SOCK}" ]]; then
    echo "WARNING: QMP socket missing; skipping screendump." >&2
    return 1
  fi
  python3 - "${QMP_SOCK}" "${PPM_FILE}" "${SCREENSHOT}" <<'PYEOF'
import json
import socket
import sys
from pathlib import Path

sock_path, ppm_path, png_path = sys.argv[1], sys.argv[2], sys.argv[3]
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(15)
s.connect(sock_path)

def read_line(f):
    line = f.readline()
    return json.loads(line) if line else {}

f = s.makefile("rwb", buffering=0)
read_line(f)  # QMP greeting
f.write(b'{"execute":"qmp_capabilities"}\n')
read_line(f)
cmd = json.dumps({"execute": "screendump", "arguments": {"filename": ppm_path}}) + "\n"
f.write(cmd.encode("utf-8"))
resp = read_line(f)
s.close()

ppm = Path(ppm_path)
if not ppm.is_file():
    print(f"ERROR: screendump did not produce {ppm_path}: {resp}", file=sys.stderr)
    sys.exit(1)

# Parse binary P6 PPM (and optionally save PNG via Pillow if available)
data = ppm.read_bytes()
idx = 0
tokens = []
while len(tokens) < 4:
    while idx < len(data) and data[idx] in b" \t\r\n":
        idx += 1
    if idx < len(data) and data[idx:idx+1] == b"#":
        while idx < len(data) and data[idx:idx+1] != b"\n":
            idx += 1
        continue
    start = idx
    while idx < len(data) and data[idx] not in b" \t\r\n":
        idx += 1
    tokens.append(data[start:idx].decode("ascii"))
# Single whitespace byte separates maxval from raw RGB pixels
idx += 1
width, height = int(tokens[1]), int(tokens[2])
raw = data[idx:]
# Sample across the frame to count distinct RGB colors quickly
step = max(1, (width * height) // 20000) * 3
colors = set()
for off in range(0, len(raw) - 2, step):
    colors.add((raw[off], raw[off + 1], raw[off + 2]))
    if len(colors) >= 256:
        break

try:
    from PIL import Image
    Image.open(ppm).save(png_path)
except Exception:
    # Fall back to preserving the PPM next to requested screenshot path
    Path(png_path).with_suffix(".ppm").write_bytes(data)

print(f"SCREENDUMP_SIZE={width}x{height} UNIQUE_COLORS={len(colors)}")
PYEOF
}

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

echo "Starting UEFI QEMU Live ISO smoke boot for ${ISO} (timeout=${TIMEOUT}s)..."
qemu-system-x86_64 \
  -machine q35 \
  "${ACCEL_ARGS[@]}" \
  -cpu "${CPU_ARG}" \
  -smp "${CPUS}" \
  -m "${MEM}" \
  -drive "if=pflash,format=raw,readonly=on,file=${OVMF_CODE}" \
  -drive "if=pflash,format=raw,file=${OVMF_VARS}" \
  -cdrom "${ISO}" \
  -boot d \
  -device virtio-vga \
  -display none \
  -qmp "unix:${QMP_SOCK},server,nowait" \
  -serial "file:${LOG}" \
  -netdev user,id=net0 \
  -device virtio-net-pci,netdev=net0 \
  -no-reboot \
  -daemonize \
  -pidfile "${PID_FILE}"

QEMU_PID="$(cat "${PID_FILE}")"
echo "QEMU running (PID ${QEMU_PID}); waiting for Live ISO boot smoke report on ${LOG}..."

START_TS="$(date +%s)"
while true; do
  if grep -q 'POIEMA_LIVE_SMOKE_PASS' "${LOG}"; then
    ELAPSED="$(( $(date +%s) - START_TS ))"
    echo "Live session markers passed in ${ELAPSED}s; polling screendump up to 30s for rendered desktop..."
    SCREEN_INFO=""
    COLORS=0
    for _ in $(seq 1 6); do
      sleep 5
      SCREEN_INFO="$(capture_screenshot || true)"
      echo "${SCREEN_INFO}"
      COLORS="$(echo "${SCREEN_INFO}" | sed -n 's/.*UNIQUE_COLORS=\([0-9]*\).*/\1/p')"
      if [[ -n "${COLORS}" && "${COLORS}" -ge "${MIN_COLORS}" ]]; then
        break
      fi
    done
    cat "${LOG}"
    if [[ -z "${COLORS}" || "${COLORS}" -lt "${MIN_COLORS}" ]]; then
      echo "FAIL: Live desktop screen appears blank (only ${COLORS:-0} unique colors < ${MIN_COLORS})." >&2
      exit 1
    fi
    echo "PASS: Project Poiema Live ISO booted to a rendered COSMIC desktop (${COLORS} sampled colors) in ${ELAPSED}s."
    exit 0
  fi

  if grep -q 'POIEMA_LIVE_SMOKE_FAIL' "${LOG}"; then
    for _ in $(seq 1 15); do
      if grep -q 'POIEMA_LIVE_SMOKE_DUMP_END' "${LOG}"; then
        break
      fi
      sleep 1
    done
    capture_screenshot || true
    echo "FAIL: Live ISO boot smoke reporter detected failure:" >&2
    cat "${LOG}" >&2
    exit 1
  fi

  if ! kill -0 "${QEMU_PID}" 2>/dev/null; then
    echo "FAIL: QEMU exited unexpectedly before live boot smoke reporter completed." >&2
    cat "${LOG}" >&2 || true
    exit 1
  fi

  ELAPSED="$(( $(date +%s) - START_TS ))"
  if (( ELAPSED >= TIMEOUT )); then
    capture_screenshot || true
    echo "FAIL: Timed out after ${TIMEOUT}s waiting for Live ISO boot smoke report." >&2
    cat "${LOG}" >&2 || true
    exit 1
  fi

  sleep 5
done
