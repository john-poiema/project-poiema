#!/usr/bin/env bash
# Record a persistent timestamped marker in /var/lib/poiema when Greenboot
# detects a failed boot so the desktop can calmly reassure the user after
# automatic recovery to the previous working version.

set -euo pipefail

mkdir -p /var/lib/poiema
date -u +"%Y-%m-%dT%H:%M:%SZ" > /var/lib/poiema/rollback-occurred
