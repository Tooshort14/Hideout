#!/bin/bash
# Builds the Windows installer on Linux, into out/.
#
# Needs: mingw-w64, nsis, npm, and Rust with the standard library's source next to the compiler
# (`rustup component add rust-src`, or rust-lang/rust's `library/` folder linked at lib/rustlib/src/rust).
#
# What goes into the app when these are set (without them that part stays off):
#   HIDEOUT_FRIENDS      the friends board, https://...
#   HIDEOUT_UPDATES      where latest.json for new versions is, https://.../latest.json
#   HIDEOUT_UPDATE_KEY   the public key they are signed with
#   VITE_SOURCE          where the source code is
# To sign a new version, also set TAURI_SIGNING_PRIVATE_KEY (the key or its file), TAURI_SIGNING_PRIVATE_KEY_PASSWORD, and
# DOWNLOADS, the folder on the web the installer goes in. That makes out/latest.json too. NOTES is what's new.
# `tools/release.sh` sets all of it.
set -euo pipefail
cd "$(dirname "$0")/.."

. tools/win-env.sh

(cd ui && npm run build)
# Two steps, because `tauri build` insists on a target that rustup installed itself.
cargo build --release --target x86_64-pc-windows-gnu -p hideout
signing=(--no-sign)
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  : "${HIDEOUT_UPDATE_KEY:?the public key that goes with it}" "${DOWNLOADS:?the folder on the web the installer goes in}"
  signing=(--config "{\"bundle\":{\"createUpdaterArtifacts\":true},\"plugins\":{\"updater\":{\"pubkey\":\"$HIDEOUT_UPDATE_KEY\"}}}")
fi
(cd app && ../ui/node_modules/.bin/tauri bundle --target x86_64-pc-windows-gnu --bundles nsis "${signing[@]}" "$@")
mkdir -p out
made=$(ls -t target/x86_64-pc-windows-gnu/release/bundle/nsis/*-setup.exe | head -1)
# Always the same name, so one link always gets the newest.
cp "$made" out/Hideout-setup.exe
rm -f out/latest.json
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  python3 -I - "$made" "$DOWNLOADS" "${NOTES:-}" <<'PY'
import json, re, sys, time
from pathlib import Path
made, downloads, notes = Path(sys.argv[1]), sys.argv[2].rstrip("/"), sys.argv[3]
version = re.search(r"_(\d+\.\d+\.\d+)_", made.name).group(1)
entry = {"signature": Path(f"{made}.sig").read_text().strip(), "url": f"{downloads}/Hideout-setup.exe"}
Path("out/latest.json").write_text(json.dumps({"version": version, "notes": notes, "pub_date": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "platforms": {"windows-x86_64": entry}}, indent=2) + "\n")
PY
fi
ls -la out/*.exe out/latest.json 2>/dev/null || true
