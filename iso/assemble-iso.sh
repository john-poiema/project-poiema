#!/usr/bin/env bash
# Assemble a bootable UEFI Live ISO from a prepared live container image
# following the Container-native ISO contract v0.1.0 (Titanoboa-compatible).
#
# Key improvements over upstream ublue-os/titanoboa@main:
#   - Places mksquashfs `-e sysroot ostree` AFTER `-comp zstd -Xcompression-level 19`
#     (fixes ublue-os/titanoboa#147 where mksquashfs silently fell back to gzip).
#   - Checks GRUB arch directories with `-d` instead of `-f`.
#   - Implants an ISO MD5 checksum via `implantisomd5` for USB media verification.
#
# Usage (host):
#   ./iso/assemble-iso.sh <live-container-image-ref> [output-dir]
#
# Usage (inside Fedora assembly container):
#   ASSEMBLE_INSIDE_CONTAINER=true /src/assemble-iso.sh

set -euo pipefail

assemble_inside_container() {
  set -x
  dnf install -y squashfs-tools xorriso yq mtools dosfstools isomd5sum

  mkdir -p \
    /work \
    /work/iso-root \
    /work/iso-root/boot/grub2 \
    /work/iso-root/images/pxeboot \
    /work/iso-root/LiveOS
  cd /work

  # Compress live rootfs with zstd level 15 (fast CI builds, near-optimal ratio);
  # `-e` MUST be last so mksquashfs honors `-comp zstd` rather than swallowing flags.
  # Do NOT pass `-all-root`: liveuser (/home/liveuser), cosmic-greeter (/var/lib/cosmic-greeter),
  # polkitd, and dbus must keep their real UID/GID ownership or the Wayland session fails to start.
  mksquashfs /rootfs /work/iso-root/LiveOS/squashfs.img \
    -noappend \
    -comp zstd \
    -Xcompression-level 15 \
    -e sysroot ostree

  local iso_config_file="/rootfs/usr/lib/bootc-image-builder/iso.yaml"
  if [[ ! -f "${iso_config_file}" ]]; then
    echo "ERROR: Missing ${iso_config_file} inside live container image" >&2
    exit 1
  fi

  local iso_label
  iso_label="$(yq -r '.label' < "${iso_config_file}")"
  if [[ -z "${iso_label}" || "${iso_label}" == "null" ]]; then
    echo "ERROR: iso.yaml is missing a valid .label field" >&2
    exit 1
  fi

  # Copy kernel and initramfs (enforce exactly one kernel)
  shopt -s nullglob
  local kernels=(/rootfs/usr/lib/modules/*/vmlinuz)
  local initrds=(/rootfs/usr/lib/modules/*/initramfs.img)
  shopt -u nullglob
  if [[ "${#kernels[@]}" -ne 1 || "${#initrds[@]}" -ne 1 ]]; then
    echo "ERROR: Expected exactly 1 vmlinuz and 1 initramfs.img under /rootfs/usr/lib/modules" >&2
    exit 1
  fi
  cp -av "${initrds[0]}" /work/iso-root/images/pxeboot/initrd.img
  cp -av "${kernels[0]}" /work/iso-root/images/pxeboot/vmlinuz

  # Copy GRUB modules if present
  for grub_arch in i386-pc arm64-efi; do
    if [[ -d "/rootfs/usr/lib/grub/${grub_arch}" ]]; then
      cp -avT "/rootfs/usr/lib/grub/${grub_arch}" "/work/iso-root/boot/grub2/${grub_arch}"
    fi
  done

  # Copy UEFI binaries
  cp -avT /rootfs/boot/efi/EFI /work/EFI

  # Generate grub.cfg from iso.yaml
  local timeout default_entry
  timeout="$(yq -r '.grub2.timeout // 10' < "${iso_config_file}")"
  default_entry="$(yq -r '.grub2.default // 0' < "${iso_config_file}")"

  local grub_cfg
  grub_cfg="$(cat <<EOF
set timeout=${timeout}
set default="${default_entry}"
set menu_auto_hide=false

function load_video {
  insmod all_video
}

load_video
set gfxpayload=keep
insmod gzio
insmod part_gpt
insmod chain

search --no-floppy --set=root -l '${iso_label}'
EOF
)"

  local entry_count
  entry_count="$(yq -r '.grub2.entries | length' < "${iso_config_file}")"
  for (( i = 0; i < entry_count; i++ )); do
    local entry_name entry_linux entry_initrd
    entry_name="$(yq -r ".grub2.entries[${i}].name" < "${iso_config_file}")"
    entry_linux="$(yq -r ".grub2.entries[${i}].linux" < "${iso_config_file}")"
    entry_initrd="$(yq -r ".grub2.entries[${i}].initrd" < "${iso_config_file}")"

    grub_cfg+=$'\n'"menuentry '${entry_name}' {"
    grub_cfg+=$'\n'"  linux ${entry_linux}"
    if [[ -n "${entry_initrd}" && "${entry_initrd}" != "null" ]]; then
      grub_cfg+=$'\n'"  initrd ${entry_initrd}"
    fi
    grub_cfg+=$'\n'"}"
  done

  for dir in /work/EFI/* /work/iso-root/boot/grub2; do
    if [[ -d "${dir}" ]]; then
      printf '%s\n' "${grub_cfg}" > "${dir}/grub.cfg"
    fi
  done

  # Copy EFI tree into iso-root/EFI as well for shim/grub prefix compatibility
  cp -avT /work/EFI /work/iso-root/EFI

  # Build FAT32 EFI System Partition image
  truncate -s 100M /work/uefi.img
  mkfs.fat -F32 /work/uefi.img
  mcopy -v -i /work/uefi.img -s /work/EFI ::

  local out_iso="/output/${iso_label}.iso"
  xorriso -as mkisofs \
    -R \
    -V "${iso_label}" \
    -partition_offset 16 \
    -appended_part_as_gpt \
    -append_partition 2 C12A7328-F81F-11D2-BA4B-00A0C93EC93B /work/uefi.img \
    -iso_mbr_part_type EBD0A0A2-B9E5-4433-87C0-68B6B72699C7 \
    -e --interval:appended_partition_2:all:: \
    -no-emul-boot \
    -iso-level 3 \
    -o "${out_iso}" \
    /work/iso-root

  implantisomd5 "${out_iso}"
}

if [[ "${ASSEMBLE_INSIDE_CONTAINER:-false}" == "true" ]]; then
  assemble_inside_container
  exit 0
fi

LIVE_IMAGE="${1:-}"
OUTPUT_DIR="${2:-./output}"

if [[ -z "${LIVE_IMAGE}" ]]; then
  echo "Usage: $0 <live-container-image-ref> [output-dir]" >&2
  exit 1
fi

SCRIPT_PATH="$(realpath "$0")"
mkdir -p "${OUTPUT_DIR}"
ABS_OUTPUT_DIR="$(realpath "${OUTPUT_DIR}")"

sudo podman run --rm \
  --cap-add sys_admin \
  --security-opt label=disable \
  -e ASSEMBLE_INSIDE_CONTAINER=true \
  -v "${SCRIPT_PATH}:/src/assemble-iso.sh:ro" \
  --mount "type=image,source=${LIVE_IMAGE},dst=/rootfs" \
  -v "${ABS_OUTPUT_DIR}:/output" \
  quay.io/fedora/fedora:latest \
  /src/assemble-iso.sh >&2

sudo chown -R "$(id -u):$(id -g)" "${ABS_OUTPUT_DIR}"
realpath "${ABS_OUTPUT_DIR}"/*.iso | head -n 1
