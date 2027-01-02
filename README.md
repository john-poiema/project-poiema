# Project Poiema

**Create • Explore • Belong**

Project Poiema is a Linux desktop built for people who just want their computer to work — seniors, non-technical family members, and everyday users who are tired of updates that break things, settings they can't find, and interfaces designed for engineers.

Poiema takes its name from the Greek *poiema* — a thing made, a work of craftsmanship. The goal is a computer that feels made *for* its owner: calm, readable, resilient, and hard to break.

> **Status: Alpha 8 — Boot-verified single-file Live Installable ISO available.** Download the ready-to-flash single `.iso` directly from [**SourceForge**](https://sourceforge.net/projects/project-poiema/files/alpha-8/project-poiema-alpha-8.iso/download) or view release notes and checksums on the [`alpha-8` GitHub pre-release](https://github.com/john-poiema/project-poiema/releases/tag/alpha-8). Currently focused on real-hardware testing and stabilization.

## Why Poiema?

Most Linux desktops are built by and for technical users. Poiema starts from the opposite end:

- **Unbreakable by design.** The operating system is immutable. Updates are staged quietly in the background and applied atomically at your next normal reboot — if anything goes wrong, Greenboot automatically rolls back after failed boots, and the previous version is always available in the boot menu. You cannot accidentally delete or corrupt the system.
- **Readable first.** Large type, high contrast, generous spacing, and contrast-aware theming designed for aging eyes and new users — not shrunk-down developer desktops.
- **Familiar, not foreign.** Choose a layout that resembles what you already know, or the Easy Read layout designed from scratch for clarity.
- **Quiet.** No nagging, no surprise restarts, no ads, no telemetry-driven upsells. Updates wait politely until you're ready.

## Built on Fedora Atomic + COSMIC

Poiema is a custom image built on **Fedora COSMIC Atomic (Fedora 45)**, using the bootc / rpm-ostree model:

- **Fedora Atomic** provides the immutable, image-based foundation: the whole OS is one versioned image, updated as a unit, with automatic rollback via Greenboot.
- **COSMIC**, the Rust-based desktop from System76, provides a modern, fast, Wayland-native interface that is highly configurable — which is what makes Poiema's layout presets possible.
- **Universal Blue's tooling** (Containerfile + GitHub Actions) builds, rechunks, signs (Cosign), smoke-boots in headless UEFI QEMU, and only promotes verified images to `:latest`. Every push to `main` and daily build passes unit tests and a real boot check before reaching users.

Because the system is image-based, a Poiema machine is never in a half-updated state, and support is simple: if a bad update ever slips through, Greenboot recovers automatically — and picking the previous version in the boot menu is always there as a safety net.

## Project Status

To keep maintenance straightforward and give early testers realistic expectations, features are separated into **what works today**, **what is partially implemented**, **what is planned**, and **what has been tested on actual hardware**.

> **Note on `alpha-8` vs `main`:** The downloadable `alpha-8` ISO predates PR #21 (the redesigned 11-step **Poiema Welcome** walkthrough). That change is merged on `main` and promoted to `:latest` — installed systems tracking `:latest` receive it automatically on their next staged update and restart.

### What works today

These are implemented in the repository and pass unit/syntax tests and CI checks (including UEFI QEMU boot checks where noted):

- **Single-file Live + Installable ISO (`alpha-8`)** — ready-to-flash `.iso` hosted on SourceForge (uploaded over pinned SSH host keys), isolated `liveuser` live session, **Poiema Live Welcome** launcher, guided Anaconda installer (Btrfs with zstd compression, Fedora 45 `systemd-tmpfiles` `/mnt` fix, dual-boot `EFI/fedora` preservation logic, and first-install Cosign digest verification). Verified in KVM UEFI QEMU for boot, desktop, Easy Read Bar rendering, and installer readiness. See [docs/installable-iso.md](docs/installable-iso.md) and [docs/sourceforge-hosting.md](docs/sourceforge-hosting.md).
- **Unified Poiema Home (`poiema-home`)** — native Rust + GTK4 Wayland layer-shell Start-Menu popup (adapting to Poiema Light/Dark mode and all four layouts, scrubbing its own `LD_PRELOAD` on startup) with plain-English search (including Wallpaper Settings) and three tabs: **My Computer** (Files & Photos, Settings, Desktop Look, Online Accounts, smart in-place Remote Help, Backups, and Welcome Guide), **My Apps** (launch, pin, and remove), and **Get Apps** (curated Flatpaks, `+ Add a Website` modal creator, and a quiet link to the full **Poiema App Store**). `/usr/bin/poiema-app-hub` is kept as a backward-compatible wrapper.
- **Guided Welcome walkthrough (`poiema-welcome`)** *(merged on `main` after `alpha-8`)* — 11-step paged first-use guide with a jump-anywhere sidebar, Back/Next controls, and `Alt`+Arrow / `Page Up`–`Page Down` shortcuts. Keeps all setup actions (layout picker, display settings, wallpaper, online accounts, Get Apps, optional Deja Dup backups), adds a layout-aware numbered map of the desktop bar and annotated **Poiema Home** tours with "Show me" buttons, and ends with a "How do I…?" quick-answers page. Finishing the tour stops it opening at login; reopen anytime from **Poiema Home → My Computer → Welcome Guide** or jump directly with `poiema-welcome --page=<id>`.
- **Four desktop layouts** via **Poiema Desktop Layout** (`poiema-layout-picker`):
  - **Easy Read** — flagship light frosted full-width bar (autostarted on first login and in the live session, hardened for Fedora 45 / PyGObject 3.58 and GTK 4.24 symbolic icons) with large labeled favorites synced to pinned apps, weather readout with optional manual town picker (with clear notice when auto-location uses `ipwho.is`), and a floating status pill for network, sound, and battery.
  - **Breeze** — familiar centered taskbar similar to Windows 11.
  - **Ember** — left-edge panel/dock similar to Ubuntu.
  - **Horizon** — bottom dock + top panel similar to macOS.

  <img width="1920" height="996" alt="Project Poiema Easy Read desktop layout" src="https://github.com/user-attachments/assets/fd1dce87-edab-4056-b23f-facb8455748a" />

- **Contrast-aware theme engine (`poiema-contrast`)** — samples the active Light/Dark wallpaper behind the taskbar or panel, refreshes `cosmic-bg` cleanly on wallpaper switch, and adapts text, symbolic icons, and scrim opacity for WCAG AA/AAA readability without a continuous polling daemon. See [docs/contrast-aware-theming.md](docs/contrast-aware-theming.md).
- **Unified branding & curated wallpapers** — glossy sky-blue squircle icons and consistent **Poiema** naming across built-in apps (**Poiema Home**, **Welcome**, **Install Project Poiema**, **Poiema Desktop Layout**, **Poiema App Store**, **Poiema Files**, **Poiema Settings**, **Poiema Terminal**, **Poiema Text Editor**, **Poiema Media Player**, **Poiema Screenshot**, and **Poiema Apps**), custom Plymouth boot splash, silk-dark COSMIC Greeter, post-login welcome splash, **Poiema Settings** organized under **Poiema Apps → System**, uncluttered taskbar defaults, and a 6-wallpaper Light/Dark gallery.
- **Stage-only auto-updates configuration** — `bootc-fetch-apply-updates.timer` runs `bootc upgrade --quiet` so updates stage in the background without surprise restarts.
- **Enforced Cosign image trust & CI promotion gates** — ships `cosign.pub` and a `default: reject` `/etc/containers/policy.json`. Every push to `main` and daily build runs unit/syntax tests, builds `:candidate`, verifies its Cosign signature, boots it in headless UEFI QEMU, and only then promotes `:latest`. Draft ISO builds never publish to SourceForge.
- **Online accounts & older-hardware defaults** — built-in sign-in for Google, Microsoft / Outlook, and Nextcloud synced with the COSMIC calendar applet and GNOME Calendar, plus zram swap, Btrfs zstd compression, and memory sysctl tuning.

### Partially implemented

These exist in the repo and work in a basic form, but have known gaps or need further polish/validation:

- **Update reminders (`poiema-update-notify`)** — detects staged updates via `bootc status --json` (with `rpm-ostree` fallback) and sends a calm notification, but does not yet provide an interactive card with a "Restart When Ready" button.
- **Greenboot automatic rollback** — the offline-safe `cosmic-greeter` / `greetd` health check (`GREENBOOT_MAX_BOOT_ATTEMPTS=3`) and one-time recovery notice (`poiema-rollback-notify`) are wired up and config-tested, but a full 3-failed-boot rollback cycle has not yet been proven end-to-end on physical hardware.
- **Accessibility & comfort controls in Welcome** — `poiema-welcome` links out to **Settings** (main page, not directly to Display) and **Wallpaper**, rather than offering one-click text scaling or high-contrast presets directly inside the guide.
- **Welcome walkthrough visual checks** — the redesigned 11-step tour was rendered and checked under GTK4/Xvfb without the COSMIC icon theme (so some bar icons appeared as placeholders there), and the **Breeze**, **Horizon**, and **Ember** desktop-bar diagrams were written from layout config files rather than real-screen screenshots.
- **Backup & restore flows** — optional Deja Dup launch is wired into Welcome and Poiema Home, but guided backup/restore and cloud-storage setup flows are still minimal.
- **Offline-payload ISO option** — the two-layer ISO workflow supports an `offline_payload` build input, but published releases are currently online-install ISOs; offline-payload ISOs have not been tested or published yet.
- **App environment isolation (`LD_PRELOAD` scrubbing)** — implemented in `poiema-home` and unit-tested, but still needs real-desktop confirmation across launched Flatpak and native apps.

### Planned

Not built yet — targeted for Beta and 1.0:

- **Tested offline-payload ISOs** — publish full offline-capable ISOs that install without an internet connection.
- **Interactive calm update card** — upgrade the staged-update notice into a friendly card with "Restart When Ready" and clear rollback reassurance.
- **Expanded accessibility & family-support polish** — one-click text scaling / high-contrast presets in Welcome, simpler printer and Wi-Fi troubleshooting, and smoother backup/restore flows.
- **Secure Boot polish** — streamline UEFI Secure Boot compatibility alongside enforced Cosign image verification.
- **Hardware compatibility matrix** — document verified laptops and desktops (especially older 4–8 GB RAM UEFI machines) as testing results come in.

### Tested on actual hardware

**What CI/automation verifies today (not physical hardware):**
- Unit and syntax test suite (`python3 -m unittest discover -s tests -p "test_*.py"`), CodeQL, and action/Python/Rust analysis.
- Headless UEFI QEMU smoke boot of the installed `:candidate` image before promoting `:latest`.
- KVM UEFI QEMU boot, desktop/Easy Read Bar rendering, and `/mnt` installer-readiness check of the Live ISO before publishing.

**Still pending real-hardware verification (no physical test runs recorded here yet):**
- Live USB boot and guided Anaconda installation on physical UEFI machines (including dual-boot preservation of existing `EFI/fedora` entries).
- End-to-end `bootc upgrade` cycles on an installed machine, plus confirming apps launched from **Poiema Home** inherit no `LD_PRELOAD`.
- End-to-end Greenboot automatic rollback after 3 failed boots and the `poiema-rollback-notify` recovery message on next login.
- Redesigned 11-step **Poiema Welcome** icons and the **Breeze**, **Horizon**, and **Ember** desktop-bar maps on a real COSMIC desktop.
- Real-world Wi-Fi, Bluetooth, audio, printer, suspend/resume, and battery behavior on older hardware (4–8 GB RAM).
- UEFI Secure Boot enabled vs disabled.

*(Early testers: as you verify runs on physical machines, please share the hardware model, ISO/image tag, and what worked or didn't so this section can be updated with confirmed results.)*

## Trying it

### Option 1: Try or Install from USB (Recommended)

Download the single, ready-to-flash **`alpha-8`** Live Installable ISO directly from SourceForge (no file reassembly needed):

1. Download [**`project-poiema-alpha-8.iso`**](https://sourceforge.net/projects/project-poiema/files/alpha-8/project-poiema-alpha-8.iso/download) (3.24 GiB) and optionally its [SHA-256 checksum](https://sourceforge.net/projects/project-poiema/files/alpha-8/project-poiema-alpha-8.iso-CHECKSUM/download) from [SourceForge Files](https://sourceforge.net/projects/project-poiema/files/alpha-8/).
2. *(Optional)* Verify the checksum:
   ```bash
   sha256sum -c project-poiema-alpha-8.iso-CHECKSUM
   ```
3. Write `project-poiema-alpha-8.iso` to an 8 GB+ USB drive using **Fedora Media Writer**, **balenaEtcher**, or **Rufus** (DD Image mode) and boot from USB.
4. Try the desktop safely, connect to Wi-Fi or Ethernet, and click **Install Project Poiema** when you're ready.

*(Prefer GitHub? Split-file mirror parts and checksums are also attached to the [`alpha-8` GitHub Release](https://github.com/john-poiema/project-poiema/releases/tag/alpha-8).)*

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

See [docs/installable-iso.md](docs/installable-iso.md) for the two-layer ISO architecture and offline payload option, [docs/sourceforge-hosting.md](docs/sourceforge-hosting.md) for single-file ISO hosting setup, and [docs/contrast-aware-theming.md](docs/contrast-aware-theming.md) for contrast engine details.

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
