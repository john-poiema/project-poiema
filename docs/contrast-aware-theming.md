# Project Poiema Contrast-Aware Theme Engine (`poiema-contrast`)

`poiema-contrast` samples the active desktop wallpaper's WCAG 2.1 relative luminance in the region behind the taskbar or panel and automatically adapts taskbar typography, symbolic glyphs, and translucent scrim opacity to maintain readability without any continuous polling daemon.

## How It Works

1. **Resolve active wallpaper & geometry** from COSMIC RON (`~/.config/cosmic/com.system76.CosmicBackground/v1/all`) or GNOME (`gsettings`), matching the active preset's panel edge (`bottom`, `top`, `left`, or `right`).
2. **Crop & downscale** only the taskbar strip (default bottom 8% → `64×16`, or vertical `16×64` for left/right docks) using fast JPEG 1/8 DCT draft decoding when available.
3. **Compute WCAG 2.1 relative luminance** with a 10% two-sided trimmed mean (`L_bg`) plus band deciles (`p10`/`p90`) to detect busy or split-horizon wallpapers.
4. **Select foreground & icon polarity with hysteresis**:
   - `L_bg < 0.18` → `dark-bg`: Crisp White (`#F8FAFC`) + white symbolic glyphs (`/usr/share/icons/poiema/symbolic/white/`)
   - `0.18 <= L_bg <= 0.24` → Hysteresis band: retains previous polarity to prevent flicker
   - `L_bg > 0.24` → `light-bg`: Charcoal (`#1F242B`) + charcoal symbolic glyphs (`/usr/share/icons/poiema/symbolic/charcoal/`)
5. **Minimum readability guardrail (scrim fallback)**:
   - **Easy Read & High-Contrast mode**: enforces **WCAG AAA (`7.0:1`)**
   - **Breeze, Horizon, Ember, GNOME**: enforces **WCAG AA (`4.5:1`)**
   - When trimmed-mean contrast or busy-band decile contrast falls below target, applies a subtle translucent scrim (`rgba(15, 23, 42, 0.55+)` for `dark-bg`, `rgba(248, 250, 252, 0.65+)` for `light-bg`), stepping opacity gently only as needed to guarantee readability.
6. **Undo support**: saves a lightweight snapshot under `~/.local/state/poiema/contrast-undo/` before writing, allowing instant revert via `poiema-contrast --undo`.

## CLI Usage

```bash
poiema-contrast                                   # Check hash cache; compute & apply if changed
poiema-contrast --force                           # Bypass hash cache (used by poiema-apply-theme)
poiema-contrast --dry-run                         # Inspect luminance, CR, and scrim without modifying files
poiema-contrast --dry-run --json --wallpaper img  # Machine-readable QA/CI check for a specific image
poiema-contrast --high-contrast --force           # Enforce WCAG AAA (7.0:1) on any preset
poiema-contrast --undo                            # Revert the previous contrast adjustment
poiema-contrast --status                          # Show cached tokens from ~/.cache/poiema/contrast.env
poiema-contrast --watch                           # Optional 300ms-debounced watcher for GNOME/non-systemd setups
```

## Outputs & Desktop Integration

- **`~/.cache/poiema/contrast.env`** (and `contrast.state`): shell-sourceable tokens (`POIEMA_CONTRAST_MODE`, `POIEMA_FG_HEX`, `POIEMA_ICON_VARIANT`, `POIEMA_BG_LUMINANCE`, `POIEMA_SCRIM_REQUIRED`, `POIEMA_WALLPAPER_HASH`, etc.).
- **Easy Read (`poiema-easy-bar`)**: loads `~/.cache/poiema/easy-bar-contrast.css` and watches `contrast.env` via `Gio.FileMonitor` (zero polling) to live-swap `@define-color` tokens and symbolic glyphs.
- **COSMIC Native (Breeze, Ember, Horizon)**: leaves window interiors untouched and only gently raises translucent panel/dock opacity when a scrim guardrail is required.
- **GNOME Shell (AlmaLinux 10 Atomic)**: generates `~/.cache/poiema/gnome-shell-contrast.css` (companion template installed at `/usr/share/poiema/contrast/gnome-shell-contrast.css`) importable at the top of `gnome-shell.css`.

## Triggers (Zero Idle Overhead)

- **Preset switch**: `poiema-apply-theme` invokes `poiema-contrast --force --preset "$PRESET"`.
- **Login**: `poiema-contrast.service` (`Type=oneshot`) + `/etc/xdg/autostart/poiema-contrast.desktop`.
- **Wallpaper change (COSMIC)**: `poiema-contrast-wallpaper.path` (`systemd.path` watching `~/.config/cosmic/com.system76.CosmicBackground/v1/all` via kernel `inotify`).
