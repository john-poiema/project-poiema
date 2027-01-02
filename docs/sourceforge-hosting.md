# SourceForge Single-File ISO Hosting

GitHub Releases limits individual files to 2 GiB, so Project Poiema's ~3.25 GiB live ISO is split into parts on GitHub Releases. To give everyday users a **single, ready-to-flash `.iso` download** with zero reassembly, Project Poiema can automatically publish the unsplit ISO, SHA-256 checksum, and a rendered `README.md` to SourceForge:

- **Project page**: https://sourceforge.net/p/project-poiema
- **Files browser**: https://sourceforge.net/projects/project-poiema/files/

## One-Time Setup

### 1. Create a dedicated SSH keypair for GitHub Actions

On your computer, generate a passphrase-free Ed25519 deploy key specifically for SourceForge releases:

```bash
ssh-keygen -t ed25519 -C "github-actions-project-poiema-sourceforge" -f ~/.ssh/poiema_sourceforge -N ""
```

This creates:
- **Public key**: `~/.ssh/poiema_sourceforge.pub` (upload to SourceForge)
- **Private key**: `~/.ssh/poiema_sourceforge` (save in GitHub Secrets)

### 2. Add the public key to SourceForge

1. Sign in to SourceForge and go to **Account Settings → SSH Settings** (https://sourceforge.net/auth/shell_services).
2. Paste the contents of `~/.ssh/poiema_sourceforge.pub` into **SSH Public Keys** and save.
3. *(Optional)* On your SourceForge **Account Settings** page, click **Generate** under **Releases API Key** if you want GitHub Actions to automatically mark each new ISO as the green **Default Download** button.

### 3. Add GitHub Actions repository secrets

In GitHub, open **john-poiema/project-poiema → Settings → Secrets and variables → Actions → New repository secret**, and add:

| Secret | Required | Value |
| --- | --- | --- |
| `SF_USERNAME` | Yes | Your SourceForge username |
| `SF_SSH_KEY` | Yes | Full contents of `~/.ssh/poiema_sourceforge` (including `-----BEGIN OPENSSH PRIVATE KEY-----` and `-----END OPENSSH PRIVATE KEY-----`) |
| `SF_API_KEY` | Optional | Your SourceForge Releases API Key (auto-updates the Default Download button) |

## Publishing Existing & Future Releases

### Re-publish an existing GitHub Release (e.g., `alpha-9`)
1. Open **Actions → Publish ISO to SourceForge** (`.github/workflows/publish-sourceforge.yml`).
2. Click **Run workflow**, keep or set `release_tag = alpha-9`, and run.
3. In ~2 minutes it downloads the `alpha-9` split parts from GitHub Releases, reassembles and verifies the SHA-256 checksum, and uploads `project-poiema-alpha-9.iso`, `project-poiema-alpha-9.iso-CHECKSUM`, and `README.md` to `/home/frs/project/project-poiema/alpha-9/` over pinned SourceForge SSH host keys (`iso/sourceforge_known_hosts`).

### Automatic publishing on all future releases
**Actions → Build Live Installable ISO** (`.github/workflows/build-iso.yml`) now has `publish_sourceforge` enabled by default (and automatically skips public upload when `draft_only = true`):
- When `SF_USERNAME` and `SF_SSH_KEY` are configured, it uploads the single unsplit ISO to SourceForge before creating the GitHub Release and adds the direct single-file download link to the GitHub Release notes.
- If the secrets are not configured yet, the SourceForge step logs a notice and skips gracefully without failing the GitHub Release.

## Ready-to-Paste SourceForge Project Page Copy

Paste these into SourceForge **Admin → Metadata** (`https://sourceforge.net/p/project-poiema/admin/overview`):

### Short Summary
```text
An approachable, unbreakable Linux desktop built on Fedora COSMIC Atomic — calm, readable, and hard to break.
```

### Full Description
```text
Project Poiema (Create • Explore • Belong) is an approachable, immutable Linux desktop built on Fedora COSMIC Atomic (Fedora 45) for seniors, non-technical family members, and everyday users who just want their computer to work.

Poiema takes its name from the Greek word for a work of craftsmanship: calm, readable, resilient, and designed around real people rather than sysadmins.

Key Highlights (Alpha 9):
- Unbreakable by design: Quiet stage-only background updates (never forces a surprise reboot, with gentle "Update Ready" reminders), Greenboot automatic rollbacks (rolls back automatically after 3 failed boots with a calm recovery notice), and end-to-end Cosign cryptographic signature verification on both first install and ongoing upgrades.
- Four switchable desktop layouts: Flagship Easy Read layout (large labeled favorites bar, weather with 5-day forecast and optional manual town picker, far-right Windows overview button, crisp high-contrast icons), plus familiar Breeze (Windows-style, sharing Poiema's weather pill), Ember (Ubuntu-style), and Horizon (macOS-style) presets.
- Glanceable calendar events on every layout: Read-only Evolution Data Server sync adds a "• N today" badge beside the clock, highlights days with events on the calendar, and shows a quick read-only summary before opening the full calendar app.
- Cohesive Poiema apps, icons & contrast-aware theming: Unified glossy icon family and consistent Poiema naming across all core desktop apps (Poiema App Store, Poiema Files, Poiema Settings, Poiema Terminal, Poiema Text Editor, Poiema Media Player, Poiema Screenshot, Poiema Apps, Power, and Windows) paired with handcrafted Project Poiema Light/Dark wallpapers and automatic WCAG AA/AAA panel contrast adjustment.
- Unified Poiema Home Start-Menu & guided Welcome tour: Native Rust + GTK4 Poiema Home popup combining Files, Settings, Wallpaper search, your installed apps, curated everyday Flatpaks, website apps, and access to the full Poiema App Store — plus a layout-aware paged Welcome walkthrough, no terminal required.
- Boot-verified Live + Installable USB ISO: Try the full COSMIC desktop safely from USB, then install with the guided Anaconda installer (Btrfs zstd compression, dual-boot EFI safe, Fedora 45 installer verified).

Source code, documentation, and issue tracker:
https://github.com/john-poiema/project-poiema
```

### Features List (one per line in SourceForge Admin)
```text
Immutable Fedora COSMIC Atomic base with quiet stage-only updates and Greenboot automatic rollbacks
End-to-end Cosign cryptographic verification for both first-time installs and OS updates
Easy Read flagship layout with large labeled buttons, Windows overview, and weather forecast pill
Switchable Breeze (Windows-style), Ember (Ubuntu-style), and Horizon (macOS-style) layouts
Glanceable calendar event indicators and read-only daily summary across all four desktop layouts
Curated Project Poiema Light/Dark wallpapers with automatic WCAG AA/AAA contrast theming
Unified Poiema icons and branding across all core desktop apps (including Poiema App Store, Files, and Settings)
Unified native Rust + GTK4 Poiema Home Start-Menu for files, settings, everyday Flatpaks, and website apps
Guided first-run Welcome walkthrough with layout-aware desktop tour, accounts, and backup setup
QEMU-verified UEFI Live + Installable USB ISO with Btrfs zstd compression and dual-boot safety
```

### Suggested Metadata Fields
- **Homepage / Project Website**: `https://github.com/john-poiema/project-poiema`
- **License**: `Apache License V2.0`
- **Categories**: `Desktop Environment`, `Operating Systems`, `Linux`
- **Intended Audience**: `End Users/Desktop`
- **Development Status**: `3 - Alpha`
