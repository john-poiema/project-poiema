# Poiema Care: Hands-Off Two-Plane Updates

Poiema Care keeps Project Poiema machines current and unbreakable without nagging, surprise restarts, or terminal commands. OS updates and Flatpak application updates run as **two strictly separate state machines**.

## Architecture

### 1. System Plane (OS Image)
- **Updater:** `bootc-fetch-apply-updates.timer` with [`10-poiema-stage-only.conf`](../files/usr/lib/systemd/system/bootc-fetch-apply-updates.service.d/10-poiema-stage-only.conf) (`bootc upgrade --quiet`, never `--apply`), backed by `AutomaticUpdatePolicy=stage` in [`rpm-ostreed.conf`](../system_files/etc/rpm-ostreed.conf).
- **Behavior:** Downloads and stages Cosign-verified OS deployments quietly at low CPU/IO priority (`Nice=10`, `IOSchedulingClass=idle`). Never forces a reboot.
- **Restart prompt rule:** **Only** a staged `bootc` / `rpm-ostree` deployment sets `restart_needed: true`, triggers the one-time `poiema-update-notify` desktop notice, and elevates the calm **Restart Now** banner inside **Poiema Home → My Computer → Poiema Care**.
- **Rollback safety:** Greenboot verifies the greeter reaches an active state after boot and automatically rolls back after 3 failed boots.

### 2. Application Plane (Flatpak)
- **Remote vs. scheduler separation:** Configuring a Flatpak remote selects and trusts the curated application source; it does **not** enable unattended updates. Project Poiema does not assume a generic `flatpak.timer` or an `UnattendedUpdates=true` remote key.
- **Poiema-managed units:**
  - **System scope (`--system`):** `poiema-flatpak-update.service` + `poiema-flatpak-update.timer` run `/usr/bin/poiema-flatpak-update --system` every 6 hours (with jitter and `Persistent=true`) and write `/var/lib/poiema/care/apps-system.json`.
  - **User scope (`--user`):** Global user units `poiema-flatpak-update.service` + `poiema-flatpak-update.timer` run `/usr/bin/poiema-flatpak-update --user` (matching Poiema Home's passwordless `--user` Flatpak installs) and write `${XDG_STATE_HOME:-~/.local/state}/poiema/care/apps-user.json`.
- **Hands-off guards:**
  - Skips unattended downloads when offline, on a metered connection (NetworkManager `Metered` property), or on discharging battery `< 20%`, recording an honest status instead of falsely claiming apps are up to date.
  - Uses `flock` locking so background timers and manual **Check Apps** clicks in Poiema Home never collide.
  - Prunes orphaned runtimes (`flatpak uninstall --unused --noninteractive --assumeyes`) after successful updates to protect smaller drives.
  - Never sets the system restart state.

### 3. Poiema Care Status Reporting
- **CLI:** `/usr/bin/poiema-care-status [--json]` reports `apps` and `system` independently:
  - `Apps: Apps are up to date` (or checking, paused, offline, needs attention, or automatic updates enabled)
  - `System: System is up to date` or `System: System restart needed`
- **UI:** **Poiema Home → My Computer** displays both planes separately inside the Poiema Care card, with a **Check Apps** action for on-demand app updates and a calm **Restart Now** confirmation dialog (with rollback reassurance) that appears **only** when an OS deployment is staged.

### 4. Live ISO Isolation
All background update units (`bootc-fetch-apply-updates.timer`, `poiema-flatpak-update.timer` in both system and global user scopes, and `poiema-update-notify.timer`) are gated by `ConditionPathExists=/run/ostree-booted` and explicitly disabled in [`iso/build-live.sh`](../iso/build-live.sh).

## On-Device Acceptance Test

1. **App update without OS restart:**
   - Install or downgrade a Flatpak app to an older commit (`sudo flatpak update --commit=<older> <app-id>` or `--user`).
   - Run the timer service: `systemctl --user start poiema-flatpak-update.service` (or `sudo systemctl start poiema-flatpak-update.service`).
   - Confirm the app updated to the latest commit, `poiema-care-status` reports `Apps: Apps are up to date`, and **no** restart prompt appears (`System: System is up to date`).
2. **Offline / error honesty:**
   - Disconnect network and run `poiema-flatpak-update --user`; confirm `poiema-care-status --json` reports `apps.state == "offline"` rather than falsely claiming apps are up to date.
3. **Staged OS deployment:**
   - Run `sudo bootc upgrade --quiet` against a newer signed image.
   - Confirm `poiema-care-status` reports `System: System restart needed`, `poiema-update-notify` fires once, and Poiema Home shows the calm **Restart Now** banner.
   - Reboot into the new deployment and verify `System: System is up to date` clears cleanly.
