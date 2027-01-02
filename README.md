# Project Poiema

**Create • Explore • Belong**

Project Poiema is a Linux desktop built for people who just want their computer to work — seniors, non-technical family members, and everyday users who are tired of updates that break things, settings they can't find, and interfaces designed for engineers.

Poiema takes its name from the Greek *poiema* — a thing made, a work of craftsmanship. The goal is a computer that feels made *for* its owner: calm, readable, resilient, and hard to break.

> **Status: Alpha 9 — Boot-verified single-file Live Installable ISO.** Download the ready-to-flash single `.iso` directly from [**SourceForge**](https://sourceforge.net/projects/project-poiema/files/alpha-9/project-poiema-alpha-9.iso/download) or view release notes and checksums on the [`alpha-9` GitHub pre-release](https://github.com/john-poiema/project-poiema/releases/tag/alpha-9). Currently focused on real-hardware testing and stabilization.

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

## What's in Alpha 9 today

- **Boot-verified single-file Live + Installable ISO** — download one ready-to-flash `.iso` directly from SourceForge (no file reassembly needed, uploaded over pinned SourceForge SSH host keys) to boot into a full live COSMIC desktop from USB, try Project Poiema safely without touching your hard drive, and install via the calm **Poiema Live Welcome** launcher and guided Anaconda installer (Btrfs with zstd compression, Fedora 45 `systemd-tmpfiles` `/mnt` fix, and first-install Cosign digest verification). Live-session conveniences (`liveuser`, autologin, installer packages) are strictly isolated to the ISO layer and never leak onto installed systems, existing `EFI/fedora` dual-boot entries are preserved safely, and every ISO release is verified end-to-end in KVM UEFI QEMU (including desktop, Easy Read Bar rendering, and installer readiness) before publishing. See [docs/installable-iso.md](docs/installable-iso.md) and [docs/sourceforge-hosting.md](docs/sourceforge-hosting.md).
- **Unified visual identity, Poiema-branded apps & curated wallpapers** — cohesive glossy sky-blue squircle icons and consistent **Poiema** naming across **Poiema Home**, **Welcome**, **Install Project Poiema**, **Poiema Desktop Layout**, **Power**, **Windows**, and all built-in desktop apps (**Poiema App Store**, **Poiema Files**, **Poiema Settings**, **Poiema Terminal**, **Poiema Text Editor**, **Poiema Media Player**, **Poiema Screenshot**, and **Poiema Apps**), paired with a clean dark silk COSMIC Greeter login screen, **Poiema Settings** tucked cleanly into **Poiema Apps → System** (and always available in **Poiema Home**), and a curated 6-wallpaper Project Poiema Light/Dark gallery with live COSMIC 1.12 wallpaper redraw fixed.
- **Quiet stage-only automatic updates & gentle reminders** — `bootc-fetch-apply-updates.timer` runs stage-only (`bootc upgrade --quiet`, never forcing a surprise reboot), paired with `poiema-update-notify` (checking `bootc status --json` with `rpm-ostree` fallback) to send a single calm notice when an update is ready for your next restart.
- **Automatic rollbacks with Greenboot** — an offline-safe greeter health check verifies `cosmic-greeter` / `greetd` reaches an active state on installed systems, automatically rolling back after 3 failed boots (`GREENBOOT_MAX_BOOT_ATTEMPTS=3`) and showing a calm one-time recovery notice (`poiema-rollback-notify`) on the next login.
- **End-to-end Cosign image verification** — ships `cosign.pub` and a strict `default: reject` `/etc/containers/policy.json` by default so both first-time Anaconda installations (verified in `%post --nochroot` against the live ISO's trusted key before switching to `--enforce-container-sigpolicy`) and ongoing `bootc` upgrades verify signatures automatically.
- **Boot-tested CI promotion** — every push to `main` and scheduled daily build runs the test suite, builds a `:candidate` image, verifies its Cosign signature, boots it in headless UEFI QEMU, and promotes `:latest` only after a clean boot. Live ISO builds also run their own UEFI QEMU desktop-render gate before uploading (and draft builds never publish to SourceForge).
- **Branded boot-to-desktop experience** — custom Plymouth boot splash, matching silk-dark COSMIC Greeter login screen, and post-login welcome splash, with visible OS references rebranded to Project Poiema throughout.
- **Four desktop layouts**, switchable anytime with the built-in **Poiema Desktop Layout** picker:
  - **Easy Read** — the flagship, and Poiema's own interface rather than a panel arrangement: a light, frosted, full-width bar (autostarted on first login and in the live session, hardened for Fedora 45 / PyGObject 3.58 and GTK 4.24) with large, clearly labeled favorites that stay in sync with your pinned apps, a weather readout with 5-day forecast and optional manual town picker (with clear notice when auto-location uses `ipwho.is`), a glanceable clock & calendar badge showing today's event count plus day markers and a read-only event summary (`alpha-9`), a far-right **Windows** overview button with matching Poiema glossy icons (`alpha-9`), and a floating status pill for network, sound, and battery. Designed from scratch for seniors and low-vision users — big targets, high contrast, nothing hidden in menus.
  - **Breeze** — a familiar, centered, taskbar-style layout similar to Windows 11, now sharing Poiema's own weather pill (5-day forecast + manual town picker, dropping the third-party Terra weather applet) and calendar event pill (`alpha-9`).
  - **Ember** — an alternative panel/dock similar to Ubuntu, with the shared glanceable calendar event pill (`alpha-9`).
  - **Horizon** — an alternative panel/dock similar to macOS, with the shared glanceable calendar event pill (`alpha-9`).

- <img width="1920" height="996" alt="Project Poiema Easy Read desktop layout" src="https://github.com/user-attachments/assets/fd1dce87-edab-4056-b23f-facb8455748a" />

- **Contrast-aware theme engine (`poiema-contrast`)** — automatically samples the active Light/Dark wallpaper behind the taskbar or panel, refreshes `cosmic-bg` cleanly on wallpaper switch, and adapts typography, symbolic glyphs, and translucent scrim opacity to enforce WCAG AA/AAA readability without a continuous polling daemon. See [docs/contrast-aware-theming.md](docs/contrast-aware-theming.md).
- **Unified Poiema Home (`poiema-home`)** — a calm, native Rust + GTK4 Start-Menu popup anchored above your desktop bar (adapting automatically to Poiema Light/Dark mode and all four layouts, scrubbing its own `LD_PRELOAD` on startup so launched apps inherit a clean environment) with universal plain-English search (including jumping straight to Wallpaper Settings) and three simple tabs: **My Computer** (Files & Photos, Settings, Desktop Look, Online Accounts, smart in-place Remote Help, Backups, and Welcome Guide), **My Apps** (click any app to open, with discreet pin and remove buttons), and **Get Apps** (curated everyday Flatpaks, a `+ Add a Website` modal creator, and a quiet link to the full **Poiema App Store**). Because Files and Get Apps live inside Poiema Home, the default taskbar stays calm and uncluttered.
- **Guided Welcome walkthrough (`poiema-welcome`)** — a paged, plain-English first-use tour with a step list you can jump around in. It covers setup (choosing a layout, display comfort, online accounts, everyday apps, and optional Deja Dup backups) and everyday navigation: a numbered map of the desktop bar for your *current* layout (Easy Read, Breeze, Horizon, or Ember), plus guided looks at Poiema Home's search, **My Computer**, **My Apps**, and **Get Apps**, each with a "Show me" button that opens the real thing. It ends with a "How do I…?" quick-answers page. Finishing the tour stops it opening at login; you can reopen it anytime from Poiema Home → My Computer → Welcome Guide (or jump to a page with `poiema-welcome --page=<id>`).
- **Online accounts & calendar sync** — built-in sign-in for Google, Microsoft / Outlook, and Nextcloud synced with GNOME Calendar, the COSMIC panel calendar applet, and Poiema's shared read-only clock event indicators (`• N today` badge, month day markers, and selected-day summary) across **all four layouts** (`alpha-9`).
- **Sensible defaults & older-hardware tuning** — curated panel applets, zram swap, Btrfs zstd compression, and memory sysctl tuning so Poiema stays responsive on machines with 4–8 GB of RAM and older drives.

## Roadmap

### Shipped in Alpha 1–9
- [x] **Glanceable calendar event indicators across all layouts** — read-only Evolution Data Server (with bounded local `.ics` fallback) integration showing a `• N today` badge beside the clock, month day markers, and a read-only selected-day event summary across Easy Read, Breeze, Horizon, and Ember (`alpha-9`).
- [x] **Easy Read Windows overview button & shared Breeze weather pill** — far-right **Windows** overview button with matching glossy Poiema `Power` and `Windows` icons on Easy Read, plus Breeze reusing Poiema's own weather pill (5-day forecast + manual town picker) in place of the third-party Terra weather applet (`alpha-9`).
- [x] **Welcome / first-run app** — guided setup and first-use navigation walkthrough in plain English (`poiema-welcome`): layout, display comfort, accounts, apps, backups, the desktop bar for your layout, and how to get around Poiema Home.
- [x] **Unified Poiema Home Start-Menu & plain-English app hub** — native Rust + GTK4 Wayland layer-shell popup (`poiema-home`, with startup `LD_PRELOAD` scrubbing in `alpha-8`) combining My Computer, My Apps, curated Get Apps, a `+ Add a Website` creator, Wallpaper Settings search, and quiet access to the full **Poiema App Store** (with `/usr/bin/poiema-app-hub` kept as a backward-compatible wrapper).
- [x] **Quiet stage-only auto-updates & gentle reminders** — background `bootc upgrade --quiet` staging (no forced reboots) paired with `poiema-update-notify` (`bootc status --json` + `rpm-ostree` fallback, `alpha-8`).
- [x] **Contrast-aware theming** — automatic WCAG AA/AAA readability enforcement behind panels and bars (`poiema-contrast`), updated for COSMIC 1.12 per-mode backgrounds and live wallpaper redraw (`alpha-6`/`alpha-7`).
- [x] **Live + Installable ISO** — zstd-compressed UEFI live ISO with isolated `liveuser` session, **Poiema Live Welcome**, dual-boot EFI safety, and guided Anaconda installation (`alpha-3`, boot-verified in `alpha-5`, live Easy Read Bar fixed in `alpha-6`, Fedora 45 installer `systemd-tmpfiles` exit 73 fixed in `alpha-7`, first-install Cosign digest verification added in `alpha-8`).
- [x] **Enforced Cosign image trust** — ships `cosign.pub` and a `default: reject` container signature policy so first-time installs and ongoing `bootc` upgrades are cryptographically verified (`alpha-4`, policy hardened & first-install check added in `alpha-8`).
- [x] **Automated UEFI QEMU boot smoke tests in CI** — gates both installed-image `:latest` promotion (`alpha-4`) and Live ISO desktop, Easy Read Bar, and `/mnt` installer-readiness verification (`alpha-5`–`alpha-9`).
- [x] **Automatic rollbacks with Greenboot** — offline-safe greeter health check rolls back automatically after 3 failed boots and shows a calm recovery notice (`alpha-4`).
- [x] **Single-file ISO hosting** — automated single unsplit `.iso` publishing to SourceForge (`alpha-5`), with pinned SSH host keys and draft-release isolation (`alpha-8`).
- [x] **Cohesive Poiema branding & curated wallpapers** — unified custom icons and consistent Poiema naming across all built-in desktop apps (`Poiema App Store`, `Poiema Files`, `Poiema Settings`, `Poiema Terminal`, `Poiema Text Editor`, `Poiema Media Player`, `Poiema Screenshot`, `Poiema Apps`, `Installer`, and `Layout Picker`), `Poiema Settings` organized under **Poiema Apps → System**, uncluttered taskbar defaults, silk-dark greeter background, and curated 6-wallpaper Light/Dark gallery (`alpha-6`–`alpha-9`).

### What's ahead (Beta & 1.0)
- [ ] **Real-hardware install, upgrade & rollback testing** — validate `alpha-9` on older UEFI hardware (including 4 GB RAM laptops), confirm clean `bootc upgrade` cycles, verify launched apps have no inherited `LD_PRELOAD`, and prove Greenboot automatic rollback end-to-end.
- [ ] **Tested offline-payload ISOs** — publish full offline-capable ISOs that can install without an internet connection.
- [ ] **Secure Boot polish** — streamline UEFI Secure Boot compatibility alongside our enforced Cosign image verification.
- [ ] **Interactive calm update card** — upgrade the staged-update notification into a friendly card with "Restart When Ready" and clear rollback reassurance.
- [ ] **Expanded accessibility & family support polish** — one-click text scaling / high-contrast presets in Welcome, simpler printer and Wi-Fi troubleshooting, and smoother backup/restore flows.

## Trying it

### Option 1: Try or Install from USB (Recommended)

Download the single, ready-to-flash **`alpha-9`** Live Installable ISO directly from SourceForge (no file reassembly needed):

1. Download [**`project-poiema-alpha-9.iso`**](https://sourceforge.net/projects/project-poiema/files/alpha-9/project-poiema-alpha-9.iso/download) and optionally its [SHA-256 checksum](https://sourceforge.net/projects/project-poiema/files/alpha-9/project-poiema-alpha-9.iso-CHECKSUM/download) from [SourceForge Files](https://sourceforge.net/projects/project-poiema/files/alpha-9/).
2. *(Optional)* Verify the checksum:
   ```bash
   sha256sum -c project-poiema-alpha-9.iso-CHECKSUM
   ```
3. Write `project-poiema-alpha-9.iso` to an 8 GB+ USB drive using **Fedora Media Writer**, **balenaEtcher**, or **Rufus** (DD Image mode) and boot from USB.
4. Try the desktop safely, connect to Wi-Fi or Ethernet, and click **Install Project Poiema** when you're ready.

*(Prefer GitHub? Split-file mirror parts and checksums are also attached to the [`alpha-9` GitHub Release](https://github.com/john-poiema/project-poiema/releases/tag/alpha-9).)*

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
