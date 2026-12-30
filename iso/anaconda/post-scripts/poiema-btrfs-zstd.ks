# Enable transparent zstd compression on Btrfs root and persist compress=zstd:1
# in /etc/fstab (especially helpful on older hardware with smaller SSDs).
%post --log=/tmp/poiema-btrfs-zstd.log
if command -v btrfs >/dev/null 2>&1; then
  btrfs property set / compression zstd || true
fi

python3 - <<'PY' || true
from pathlib import Path

fstab = Path("/etc/fstab")
if fstab.exists():
    lines = fstab.read_text(encoding="utf-8").splitlines()
    updated = []
    for line in lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            updated.append(line)
            continue
        parts = line.split()
        if len(parts) >= 4 and parts[1] == "/" and parts[2] == "btrfs":
            opts = parts[3].split(",")
            if not any(opt.startswith("compress=") for opt in opts):
                opts.append("compress=zstd:1")
                parts[3] = ",".join(opts)
                line = "\t".join(parts)
        updated.append(line)
    fstab.write_text("\n".join(updated) + "\n", encoding="utf-8")
PY
%end
