#!/usr/bin/env bash
# Run from the release checkout on a clean macOS runner. Optionally pass a DMG path.
set -euo pipefail

if (( $# == 0 )); then
  set -- src-tauri/target/universal-apple-darwin/release/bundle/dmg/*.dmg
fi
if (( $# != 1 )) || [[ ! -f "$1" || ! -s "$1" ]]; then
  echo "Expected exactly one nonempty universal ModDeck DMG." >&2
  exit 1
fi

hdiutil verify "$1"
volume=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/moddeck-dmg.XXXXXX")
mounted=false
cleanup() {
  if [[ "$mounted" == true ]]; then
    hdiutil detach "$volume" || hdiutil detach -force "$volume"
  fi
  if [[ -d "$volume" ]]; then
    rmdir "$volume"
  fi
}
trap cleanup EXIT
hdiutil attach -readonly -nobrowse -mountpoint "$volume" "$1"
mounted=true

python3 - "$volume" <<'PY'
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

config = json.loads(Path("src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
apps = list(Path(sys.argv[1]).glob("*.app"))
if len(apps) != 1 or apps[0].is_symlink():
    raise SystemExit("Expected one application bundle in the mounted DMG.")
app = apps[0]
subprocess.run(["codesign", "--verify", "--deep", "--strict", "--all-architectures",
                "--verbose=2", app], check=True)
info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
if (info["CFBundleIdentifier"] != config["identifier"]
        or info["CFBundleShortVersionString"] != config["version"]):
    raise SystemExit("DMG bundle identifier or version differs from the release checkout.")

binary = app / "Contents/MacOS" / info["CFBundleExecutable"]
arches = subprocess.check_output(["lipo", "-archs", binary], text=True).split()
if not {"arm64", "x86_64"}.issubset(arches):
    raise SystemExit(f"Expected a universal executable, found {arches}.")

# Exercise the actual packaged executable, SQLite startup and stdio transport.
# Close stdin after initialization so the process exits without any tool calls.
request = {
    "jsonrpc": "2.0", "id": 1, "method": "initialize",
    "params": {"protocolVersion": "2024-11-05", "capabilities": {},
               "clientInfo": {"name": "package-test", "version": "1"}},
}
with tempfile.TemporaryDirectory() as home:
    result = subprocess.run(
        [binary, "--mcp"], input=json.dumps(request) + "\n", text=True,
        stdout=subprocess.PIPE, timeout=30, check=True, cwd=home,
        env={"HOME": home, "TMPDIR": home, "PATH": os.environ["PATH"]},
    )
response = json.loads(result.stdout)
server = response.get("result", {}).get("serverInfo", {})
if (response.get("id") != request["id"] or server.get("name") != config["productName"]
        or server.get("version") != config["version"]):
    raise SystemExit("The packaged app did not return the expected initialization response.")
print(f"Verified {app.name} {server['version']} ({', '.join(arches)}) and native stdio startup.")
PY
