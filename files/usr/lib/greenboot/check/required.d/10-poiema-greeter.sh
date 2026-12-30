#!/usr/bin/env bash
# Project Poiema required Greenboot desktop health check.
#
# Offline-safe: never checks internet/DNS or waits for a user to log in.
# Verifies that when the system boots into graphical.target, the login manager
# (cosmic-greeter or greetd) reaches active state and stays up without crash-looping.

set -euo pipefail

# Only enforce the graphical check when graphical.target is the default/active target.
# Rescue, emergency, or explicit multi-user boots should not trigger a desktop rollback.
if ! systemctl is-active --quiet graphical.target && \
   [[ "$(systemctl get-default 2>/dev/null || true)" != "graphical.target" ]]; then
  echo "poiema-greeter check: non-graphical target; skipping."
  exit 0
fi

# Detect whichever greeter unit is configured on this image
GREETER_UNIT=""
for candidate in cosmic-greeter.service greetd.service; do
  if systemctl is-enabled --quiet "${candidate}" 2>/dev/null || \
     systemctl is-active --quiet "${candidate}" 2>/dev/null; then
    GREETER_UNIT="${candidate}"
    break
  fi
done

if [[ -z "${GREETER_UNIT}" ]]; then
  echo "ERROR: Neither cosmic-greeter.service nor greetd.service is enabled or active." >&2
  exit 1
fi

# Wait up to 30s for the greeter to come up (accommodates older hardware and VMs)
for _ in $(seq 1 30); do
  if systemctl is-active --quiet "${GREETER_UNIT}"; then
    # Confirm it stays up for 3s to catch immediate crash loops
    sleep 3
    if systemctl is-active --quiet "${GREETER_UNIT}"; then
      echo "poiema-greeter check: ${GREETER_UNIT} is active and stable."
      exit 0
    fi
  fi
  sleep 1
done

echo "ERROR: ${GREETER_UNIT} failed to reach a stable active state within 30s." >&2
systemctl status "${GREETER_UNIT}" --no-pager >&2 || true
exit 1
