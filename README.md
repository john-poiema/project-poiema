# Project Poiema

**Create • Explore • Belong**

Project Poiema is a Linux desktop built for people who just want their computer to work — seniors, non-technical family members, and everyday users who are tired of updates that break things, settings they can't find, and interfaces designed for engineers.

Poiema takes its name from the Greek *poiema* — a thing made, a work of craftsmanship. The goal is a computer that feels made *for* its owner: calm, readable, resilient, and hard to break.

> **Status: Alpha 4 — Live Installable ISO with automatic rollbacks & verified updates.** You can try Project Poiema from a live USB and install it with a guided graphical installer via the [`alpha-4` pre-release](https://github.com/john-poiema/project-poiema/releases/tag/alpha-4). Expect active development and rough edges as we test across real hardware.

## Why Poiema?

Most Linux desktops are built by and for technical users. Poiema starts from the opposite end:

- **Unbreakable by design.** The operating system is immutable. Updates are staged in the background and applied atomically at reboot — if anything goes wrong, Greenboot automatically rolls back after failed boots, and the previous version is always available in the boot menu. You cannot accidentally delete or corrupt the system.
- **Readable first.** Large type, high contrast, generous spacing, and contrast-aware theming designed for aging eyes and new users — not shrunk-down developer desktops.
- **Familiar, not foreign.** Choose a layout that resembles what you already know, or the Easy Read layout designed from scratch for clarity.
- **Quiet.** No nagging, no surprise restarts, no ads, no telemetry-driven upsells. Updates wait politely until you're ready.

## Built on Fedora Atomic + COSMIC

Poiema is a custom image built on **Fedora COSMIC Atomic (Fedora 45)**, using the bootc / rpm-ostree model:

- **Fedora Atomic** provides the immutable, image-based foundation: the whole OS is one versioned image, updated as a unit, with automatic rollback via Greenboot.
- **COSMIC**, the Rust-based desktop from System76, provides a modern, fast, Wayland-native interface that is highly configurable — which is what makes Poiema's layout presets possible.
- **Universal Blue's tooling** (Containerfile + GitHub Actions) builds, rechunks, signs (Cosign), smoke-boots in headless UEFI QEMU, and only promotes verified images to `:latest`. Every push to `main` and daily build passes unit tests and a real boot check before reaching users.

Because the system is image-based, a Poiema machine is never in a half-updated state, and support is simple: if a bad update ever slips through, Greenboot recovers automatically — and picking the previous version in the boot menu is always there as a safety net.

## What's in Alpha 4 today

- **Live + Installable ISO** — boot into a full live COSMIC desktop from USB to try Project Poiema safely without touching your hard drive, then install via the calm **Poiema Live Welcome** launcher and guided Anaconda installer (Btrfs with zstd compression). Live-session conveniences (`liveuser`, autologin, installer packages) are strictly isolated to the ISO layer and never leak onto installed systems, and existing `EFI/fedora` dual-boot entries are preserved safely. See [docs/installable-iso.md](docs/installable-iso.md).
- **Automatic rollbacks with Greenboot** — an offline-safe greeter health check verifies `cosmic-greeter` / `greetd` reaches an active state on installed systems, automatically rolling back after 3 failed boots (`GREENBOOT_MAX_BOOT_ATTEMPTS=3`) and showing a calm one-time recovery notice (`poiema-rollback-notify`) on the next login.
- **Cryptographically verified updates (Cosign)** — ships `cosign.pub` and `/etc/containers/policy.json` by default so both Anaconda installations (`bootc switch --enforce-container-sigpolicy`) and ongoing `bootc` upgrades verify signatures automatically.
- **Boot-tested CI promotion** — every push to `main` and scheduled daily build runs the test suite, builds a `:candidate` image, verifies its Cosign signature, boots it in headless UEFI QEMU, and promotes `:latest` only after a clean boot.
- **Branded boot-to-desktop experience** — custom Plymouth boot splash, COSMIC Greeter login screen, and post-login welcome splash, with visible OS references rebranded to Project Poiema throughout.
- **Four desktop layouts**, switchable anytime with the built-in **Poiema Desktop Layout** picker:
  - **Easy Read** — the flagship, and Poiema's own interface rather than a panel arrangement: a light, frosted, full-width bar (autostarted on first login) with large, clearly labeled favorites that stay in sync with your pinned apps, a weather readout with an optional manual town picker (and clear notice when auto-location uses `ipwho.is`), and a floating status pill for network, sound, and battery. Designed from scratch for seniors and low-vision users — big targets, high contrast, nothing hidden in menus.
  - **Breeze** — a familiar, centered, taskbar-style layout similar to Windows 11.
  - **Ember** — an alternative panel/dock similar to Ubuntu.
  - **Horizon** — an alternative panel/dock similar to macOS.

- <img width="1920" height="996" alt="Project Poiema Easy Read desktop layout" src="https://github.com/user-attachments/assets/fd1dce87-edab-4056-b23f-facb8455748a" />

- **Contrast-aware theme engine (`poiema-contrast`)** — automatically samples the active wallpaper behind the taskbar or panel and adapts typography, symbolic glyphs, and translucent scrim opacity to enforce WCAG AA/AAA readability without a continuous polling daemon. See [docs/contrast-aware-theming.md](docs/contrast-aware-theming.md).
- **Guided Welcome app (`poiema-welcome`) & Poiema Home (`poiema-home`)** — plain-English first-run setup for choosing a layout, tuning display comfort, connecting online accounts, installing everyday apps, and setting up optional file backups with Deja Dup.
- **Poiema App Hub (`poiema-app-hub`)** — a native Rust + GTK4 plain-English software store where users can install everyday Flatpak apps by what they do and turn favorite websites into desktop WebApps.
- **Online accounts & calendar sync** — built-in sign-in for Google, Microsoft / Outlook, and Nextcloud synced with the COSMIC panel calendar applet and GNOME Calendar.
- **Gentle update notifications (`poiema-update-notify`)** — quietly lets you know when a staged atomic update is ready to apply on your next restart.
- **Sensible defaults & older-hardware tuning** — curated panel applets, zram swap, Btrfs zstd compression, and memory sysctl tuning so Poiema stays responsive on machines with 4–8 GB of RAM and older drives.

## Roadmap

### Shipped in Alpha 1–4
- [x] **Welcome / first-run app** — guided setup in plain English (`poiema-welcome`) with layout, display comfort, accounts, apps, and backup guidance.
- [x] **Plain-English software store** — native Rust + GTK4 **Poiema App Hub** (`poiema-app-hub`) with everyday app categories and a website-to-WebApp creator.
- [x] **Gentle update notifications** — quiet notification when a staged update is ready for your next reboot (`poiema-update-notify`).
- [x] **Contrast-aware theming** — automatic WCAG AA/AAA readability enforcement behind panels and bars (`poiema-contrast`).
- [x] **Live + Installable ISO** — zstd-compressed UEFI live ISO with isolated `liveuser` session, **Poiema Live Welcome**, dual-boot EFI safety, and guided Anaconda installation (`alpha-3`, refined in `alpha-4`).
- [x] **Enforced Cosign image trust** — ships `cosign.pub` and container signature policy by default so every `bootc` install and upgrade is cryptographically verified (`alpha-4`).
- [x] **Automated UEFI QEMU boot smoke tests & gated promotion in CI** — every build runs unit tests and boots in headless UEFI QEMU before promoting `:latest` (`alpha-4`).
- [x] **Automatic rollbacks with Greenboot** — offline-safe greeter health check rolls back automatically after 3 failed boots and shows a calm recovery notice (`alpha-4`).

### What's ahead (Beta & 1.0)
- [ ] **Real-hardware install & boot testing** — validate the `alpha-4` live ISO, dual-boot preservation, and Greenboot rollback behavior across UEFI laptops, older PCs, common Wi-Fi chipsets, and Intel/AMD/NVIDIA GPUs.
- [ ] **Single-file ISO hosting & offline installs** — add direct CDN/object-storage hosting (no manual split-file reassembly) and publish tested offline-payload ISOs that don't require internet during installation.
- [ ] **Secure Boot polish** — streamline UEFI Secure Boot compatibility alongside our enforced Cosign image verification.
- [ ] **Interactive calm update card** — upgrade the staged-update notification into a friendly card with "Restart When Ready" and clear rollback reassurance.
- [ ] **Expanded accessibility & family support polish** — one-click text scaling / high-contrast presets in Welcome, simpler printer and Wi-Fi troubleshooting, and smoother backup/restore flows.

## Trying it

### Option 1: Try or Install from USB (Recommended)

Download the latest Live Installable ISO from the [**Project Poiema Releases**](https://github.com/john-poiema/project-poiema/releases) page (latest: [`alpha-4`](https://github.com/john-poiema/project-poiema/releases/tag/alpha-4)):

1. Download the release assets (`project-poiema-alpha-4.iso.part-*`, `project-poiema-alpha-4.iso-CHECKSUM`, and `REASSEMBLE.txt`) into the same folder.
2. Reassemble and verify the ISO (see `REASSEMBLE.txt` for Windows, macOS, and Linux commands):
   ```bash
   cat project-poiema-alpha-4.iso.part-* > project-poiema-alpha-4.iso
   sha256sum -c project-poiema-alpha-4.iso-CHECKSUM
   ```
3. Write the ISO to an 8 GB+ USB drive using **Fedora Media Writer**, **balenaEtcher**, or **Rufus** (DD Image mode) and boot from USB.
4. Try the desktop safely, connect to Wi-Fi or Ethernet, and click **Install Project Poiema** when you're ready.

### Option 2: Switch from an existing Fedora Atomic / bootc system

If you already run a Fedora Atomic / bootc system, you can switch directly to the published Poiema image:

```bash
sudo bootc switch ghcr.io/john-poiema/project-poiema:latest
```

Reboot, and pick the previous deployment in the boot menu if you want to go back — that's the Atomic safety net working as intended.

## Building

The base OS image is defined by [`Containerfile`](Containerfile) and built by GitHub Actions (`.github/workflows/build.yml`) on every push to `main` and on a daily schedule. Local builds use the included [`Justfile`](Justfile):

```bash
just build
```

To build a bootable Live + Installable ISO (with the isolated `liveuser` session and guided Anaconda installer), trigger the **Build Live Installable ISO** workflow (`.github/workflows/build-iso.yml`) or run locally:

```bash
just build-live-iso
```

See [docs/installable-iso.md](docs/installable-iso.md) for the two-layer ISO architecture, offline payload option, and GitHub Releases publishing flow, and [docs/contrast-aware-theming.md](docs/contrast-aware-theming.md) for contrast engine details.

## Project principles

1. **The user is not a sysadmin.** Nothing important should require a terminal.
2. **Never break a working machine.** Atomic updates and rollback are non-negotiable.
3. **Readable beats clever.** If a choice trades clarity for elegance, clarity wins.
4. **Old hardware deserves respect.** A 2013 computer that still works should keep working.
5. **Calm technology.** The computer waits for the person, not the other way around.

## License

Apache License 2.0. See [LICENSE](LICENSE).

---

*Project Poiema — Create • Explore • Belong.*
