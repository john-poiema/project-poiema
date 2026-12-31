# Project Poiema Installable Live ISO

Project Poiema ships a live, bootable UEFI ISO so everyday users can try the COSMIC desktop from USB and install Project Poiema with a guided graphical installer — without touching a terminal.

## Architecture: Clean Base OS vs. Isolated Live ISO Layer

To guarantee that live-USB conveniences (`liveuser`, passwordless `sudo`, `greetd` autologin, Anaconda, and `dracut-live`) **never** leak onto an installed machine, the image is split into two layers:

1. **Base OS image ([`Containerfile`](../Containerfile))** → `ghcr.io/john-poiema/project-poiema:<tag>`
   - Clean Fedora COSMIC Atomic 45 bootc image.
   - Contains Plymouth branding, Poiema desktop apps (`poiema-easy-bar`, `poiema-home`, `poiema-app-hub`, `poiema-layout-picker`, `poiema-contrast`, `poiema-welcome`, `poiema-update-notify`), and `bootc container lint`.
   - Has **no** `liveuser`, **no** autologin, and **no** installer packages.

2. **Live ISO layer ([`iso/Containerfile`](../iso/Containerfile))** → ephemeral `localhost/project-poiema-live:<tag>`
   - Layered strictly `FROM ghcr.io/john-poiema/project-poiema:<tag>` during ISO creation and never pushed as the OS image.
   - Adds `dracut-live` initramfs modules, UEFI `shim`/`grub2` binaries, `/var/tmp` tmpfs sizing (`var-tmp.mount`), and `/usr/lib/bootc-image-builder/iso.yaml`.
   - Adds `anaconda-live` / Anaconda WebUI with the Project Poiema profile ([`iso/anaconda/profile.d/poiema.conf`](../iso/anaconda/profile.d/poiema.conf)) matching `os_id = poiema` and profile-driven Btrfs + `zstd:1` automatic partitioning.
   - Adds the isolated `liveuser` session, `greetd` autologin, polkit rule for passwordless `liveinst`, and the **Poiema Live Welcome** launcher ([`iso/live-welcome/poiema-live-welcome`](../iso/live-welcome/poiema-live-welcome)).
   - Installs the clean `ghcr.io/john-poiema/project-poiema:<tag>` container image onto the target disk via `ostreecontainer` and configures persistent atomic updates with `bootc switch --mutate-in-place`.

3. **ISO Assembler ([`iso/assemble-iso.sh`](../iso/assemble-iso.sh))**
   - Implements the Container-native ISO contract v0.1.0 (Titanoboa-compatible).
   - Compresses `/LiveOS/squashfs.img` using `zstd` level 19 with `-e sysroot ostree` placed last (avoiding the upstream `mksquashfs` argument-ordering bug that falls back to `gzip`).
   - Implants an ISO MD5 checksum via `implantisomd5` for USB media verification.

## Building and Publishing a Release in GitHub Actions

Trigger **Actions → Build Live Installable ISO → Run workflow** (`.github/workflows/build-iso.yml`) with:

- `image_tag`: Published GHCR tag to build from (default: `latest`).
- `release_tag`: **New** GitHub Release tag to create (e.g., `alpha-8`).
- `offline_payload`:
  - `false` (default): Compact ISO (~2.5–3.5 GiB). Installs the clean image from GHCR over Wi-Fi/Ethernet.
  - `true`: Embeds the clean container image inside the ISO's `containers-storage` for fully offline installs (larger ISO).
- `publish_release`: Upload assets to a GitHub Release (`true` by default).
- `draft_only`: Leave the GitHub Release as a draft for manual review before publishing (`false` by default).

### Immutable GitHub Releases

GitHub immutable releases reject asset uploads after a release is published. The workflow handles this automatically:

1. **Fail-fast check**: Aborts immediately if `release_tag` already exists as a published release.
2. **Draft upload**: Creates a draft prerelease, splits the ISO into 1900 MiB parts if larger than 1.9 GiB, verifies the reassembled SHA-256 checksum, and uploads all assets (`*.part-*` or `*.iso`, `*-CHECKSUM`, and `REASSEMBLE.txt`).
3. **Publish**: Verifies assets are attached and publishes the draft release via `gh release edit --draft=false`.

## Building Locally

On a Linux host with `podman` and `sudo`:

```bash
just build-live-iso
```

Or step by step:

```bash
sudo podman build \
  --cap-add sys_admin --security-opt label=disable \
  --build-arg BASE_IMAGE=ghcr.io/john-poiema/project-poiema:latest \
  --build-arg IMAGE_REF=ghcr.io/john-poiema/project-poiema \
  --build-arg IMAGE_TAG=latest \
  -t localhost/project-poiema-live:latest \
  -f iso/Containerfile iso

./iso/assemble-iso.sh localhost/project-poiema-live:latest ./output
```

The resulting bootable ISO is written to `output/PROJECT-POIEMA.iso`.
