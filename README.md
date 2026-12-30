# Project Poiema

**Create • Explore • Belong**

Project Poiema is a Linux desktop built for people who just want their computer to work — seniors, non-technical family members, and everyday users who are tired of updates that break things, settings they can't find, and interfaces designed for engineers.

Poiema takes its name from the Greek *poiema* — a thing made, a work of craftsmanship. The goal is a computer that feels made *for* its owner: calm, readable, resilient, and hard to break.

> **Status: Alpha 1, in active development.** The image builds and boots, but there is no public installer ISO or release yet. Expect rough edges.

## Why Poiema?

Most Linux desktops are built by and for technical users. Poiema starts from the opposite end:

- **Unbreakable by design.** The operating system is immutable. Updates are staged in the background and applied atomically at reboot — if anything goes wrong, the previous version is still there in the boot menu. You cannot accidentally delete or corrupt the system.
- **Readable first.** Large type, high contrast, generous spacing, and layouts designed for aging eyes and new users — not shrunk-down developer desktops.
- **Familiar, not foreign.** Choose a layout that resembles what you already know, or the Easy Read layout designed from scratch for clarity.
- **Quiet.** No nagging, no surprise restarts, no ads, no telemetry-driven upsells. Updates wait politely until you're ready.

## Built on Fedora Atomic + COSMIC

Poiema is a custom image built on **Fedora COSMIC Atomic**, using the bootc / rpm-ostree model:

- **Fedora Atomic** provides the immutable, image-based foundation: the whole OS is one versioned image, updated as a unit, with automatic rollback.
- **COSMIC**, the Rust-based desktop from System76, provides a modern, fast, Wayland-native interface that is highly configurable — which is what makes Poiema's layout presets possible.
- **Universal Blue's tooling** (Containerfile + GitHub Actions) builds, signs (Cosign), and publishes the image. Every push to `main` produces a new signed image; a scheduled daily build keeps it current with Fedora.

Because the system is image-based, a Poiema machine is never in a half-updated state, and support is simple: "reboot and pick the previous version" fixes almost anything.

## What's in Alpha 1 today

- **Branded boot-to-desktop experience** — custom Plymouth boot splash, login screen, and post-login welcome splash, with Fedora references rebranded to Project Poiema throughout.
- **Four desktop layouts**, switchable with the built-in **Poiema Desktop Layout** picker:
  - **Easy Read** — the flagship, and Poiema's own interface rather than a panel arrangement: a light, frosted, full-width bar with large, clearly labeled favorites that stay in sync with your pinned apps, and a floating status pill for network, sound, and battery. Designed from scratch for seniors and low-vision users — big targets, high contrast, nothing hidden in menus.
  - **Breeze** — a familiar, centered, taskbar-style layout similar to Windows 11.
  - **Ember** — an alternative panel/dock similar to Ubuntu.
  - **Horizon** — an alternative panel/dock similar to MacOS.

- <img width="1920" height="996" alt="image" src="https://github.com/user-attachments/assets/fd1dce87-edab-4056-b23f-facb8455748a" />

- **Sensible defaults** — weather applet preconfigured (Fahrenheit, auto-location), Poiema launcher icon in the app library, curated panel applets with the confusing extras removed.
- **Tuned for older hardware** — zram swap and memory sysctl tuning so Poiema stays responsive on machines with 4–8 GB of RAM and spinning disks, not just new PCs.

## Roadmap

Planned, not yet built:

- [ ] **Welcome / first-run app** — guided setup in plain English: name, Wi-Fi, layout choice, accessibility options.
- [ ] **Plain-English software store** — install apps by what they do ("video calls with family"), not by package name, including a website-to-WebApp converter for services that live in the browser.
- [ ] **Calm update card** — staged updates surfaced as one friendly card: "An update is ready. Restart when convenient."
- [ ] **Installable ISO** — a tested live image with persistence, so Poiema can be tried from USB and installed without touching a terminal.
- [ ] **Contrast-aware theming** — themes that check their own readability.

## Trying it

There is no public ISO yet. If you already run a Fedora Atomic / bootc system, you can switch to the Poiema image:

```bash
sudo bootc switch ghcr.io/john-poiema/project-poiema:latest
```

Reboot, and pick the previous deployment in the boot menu if you want to go back — that's the Atomic safety net working as intended.

> Note: verify the published image name/registry before relying on the command above; it may change before the first release.

## Building

The image is defined by the `Containerfile` in this repository and built by GitHub Actions (`.github/workflows/build.yml`) on every push to `main` and on a daily schedule. Local builds use the included `Justfile`:

```bash
just build
```

To build a bootable Live + Installable ISO (with isolated `liveuser` session and guided Anaconda installer), trigger the **Build Live Installable ISO** workflow (`.github/workflows/build-iso.yml`) or run locally:

```bash
just build-live-iso
```

See [docs/installable-iso.md](docs/installable-iso.md) for details on the two-layer ISO architecture, offline payload option, and GitHub Releases publishing flow.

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
