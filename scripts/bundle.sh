#!/usr/bin/env bash
# Builds the installer for this machine, with the helper and the NetBird client inside.
# Extra arguments go to `tauri build`. Runs in Git Bash on Windows.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=$(rustc -vV | sed -n 's/^host: //p')
binaries="$root/apps/desktop/src-tauri/binaries"
case $target in
  *windows*) exe=.exe config=bundle.windows.json ;;
  *apple*) exe= config=bundle.macos.json ;;
  *) echo "no installer for $target yet" >&2; exit 1 ;;
esac

[ -f "$binaries/netbird-$target$exe" ] || "$root/scripts/build-netbird.sh" "$target"
cd "$root"
cargo build --release --locked -p zerohub-helper
cp "target/release/zerohub-helper$exe" "$binaries/zerohub-helper-$target$exe"
cd apps/desktop
pnpm install --frozen-lockfile
pnpm tauri build --config "src-tauri/$config" "$@"
