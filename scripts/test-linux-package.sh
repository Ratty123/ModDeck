#!/usr/bin/env bash
# Run from the release checkout after building the deb and appimage bundles.
set -euo pipefail
shopt -s nullglob

fail() { echo "Linux package check failed: $*" >&2; exit 1; }

bundle=${1:-src-tauri/target/release/bundle}
debs=("$bundle"/deb/*.deb)
images=("$bundle"/appimage/*.AppImage)
(( ${#debs[@]} == 1 && ${#images[@]} == 1 )) ||
  fail "expected exactly one .deb and one .AppImage under $bundle"

version=$(jq -er '.version' package.json)
deb=${debs[0]}
dpkg-deb --field "$deb" Package Version Architecture Depends Description
package=$(dpkg-deb --field "$deb" Package)
[[ $package == moddeck || $package == mod-deck ]] || fail "unexpected Debian package $package"
[[ $(dpkg-deb --field "$deb" Version) == "$version" ]] || fail "expected version $version"
[[ $(dpkg-deb --field "$deb" Architecture) == amd64 ]] || fail "expected amd64"

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
dpkg-deb --extract "$deb" "$tmp/deb"
# Exercise the AppImage runtime without FUSE or a system install. Leave release files untouched.
install -m 755 "${images[0]}" "$tmp/ModDeck.AppImage"
cd "$tmp"
env -i PATH=/usr/bin:/bin HOME="$tmp" timeout 60s ./ModDeck.AppImage --appimage-extract >/dev/null

smoke() {
  local root=$1 entry=$2 home="$tmp/$1-home"
  [[ -f $root/usr/bin/moddeck && -x $root/usr/bin/moddeck ]] || fail "$root lacks executable usr/bin/moddeck"
  [[ -f $entry && -x $entry ]] || fail "$entry is not executable"
  mkdir -m 700 -p "$home/runtime"
  echo "Testing $entry with a disposable profile"

  # Never inherit the runner's desktop session, app settings or service configuration.
  # Only MCP initialization and the signed-out window are exercised.
  env -i PATH=/usr/bin:/bin LANG=C.UTF-8 HOME="$home" XDG_RUNTIME_DIR="$home/runtime" \
    GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 \
    timeout --kill-after=5s 60s xvfb-run -a -s '-screen 0 1440x900x24' \
    dbus-run-session -- bash -s -- "$entry" "$version" <<'SMOKE'
set -euo pipefail
entry=$1
version=$2
request='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"package-test","version":"1"}}}'
timeout --kill-after=2s 20s "$entry" --mcp <<<"$request" >"$HOME/response"
# Some AppRun wrappers also print startup messages.
jq -Rse --arg version "$version" '
  any(split("\n")[] | fromjson?; .id == 1 and .result.serverInfo.name == "ModDeck"
    and .result.serverInfo.version == $version)
' "$HOME/response" >/dev/null || { echo "Invalid ModDeck MCP handshake" >&2; exit 1; }

"$entry" </dev/null &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true' EXIT
timeout 20s xdotool search --sync --onlyvisible --name '^ModDeck$' >/dev/null ||
  { echo "No visible ModDeck window" >&2; exit 1; }
sleep 3
kill -0 "$pid"
xdotool search --onlyvisible --name '^ModDeck$' >/dev/null
echo "ModDeck $version answered MCP initialization and kept its window open"
SMOKE
}

smoke deb "$tmp/deb/usr/bin/moddeck"
smoke squashfs-root "$tmp/squashfs-root/AppRun"
