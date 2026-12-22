#!/usr/bin/env bash
# Builds the patched NetBird client for a Rust target into apps/desktop/src-tauri/binaries.
# usage: scripts/build-netbird.sh aarch64-apple-darwin|x86_64-apple-darwin|x86_64-pc-windows-msvc
set -euo pipefail
version=v0.85.2
commit=4e4ed365f7691babb7a44d5d5be85a70784ea8a9
wintun=wintun-0.14.1.zip
wintun_sha256=07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51

target=${1:?usage: $0 <rust target>}
exe=
case $target in
  # The macOS client needs cgo, so it builds on a Mac only.
  aarch64-apple-darwin) export GOOS=darwin GOARCH=arm64 CGO_ENABLED=1 ;;
  x86_64-apple-darwin) export GOOS=darwin GOARCH=amd64 CGO_ENABLED=1 CC="clang -arch x86_64" ;;
  x86_64-pc-windows-msvc) export GOOS=windows GOARCH=amd64 CGO_ENABLED=0 exe=.exe ;;
  *) echo "unknown target $target" >&2; exit 1 ;;
esac
export MACOSX_DEPLOYMENT_TARGET=13.0
export CGO_CFLAGS="-O2 -mmacosx-version-min=13.0" CGO_LDFLAGS="-mmacosx-version-min=13.0"

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/apps/desktop/src-tauri/binaries"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

git -c advice.detachedHead=false clone -q --depth 1 --branch "$version" https://github.com/netbirdio/netbird "$work/netbird"
[ "$(git -C "$work/netbird" rev-parse HEAD)" = "$commit" ] || { echo "$version is not $commit" >&2; exit 1; }
cd "$work/netbird"
git apply "$root"/patches/netbird/*.patch
go build -trimpath -ldflags "-s -w -X github.com/netbirdio/netbird/version.version=${version#v}" \
  -o "$out/netbird-$target$exe" ./client
cp LICENSE "$out/LICENSE-netbird.txt"

if [ -n "$exe" ]; then
  cd "$work"
  curl -fsSLO "https://www.wintun.net/builds/$wintun"
  actual=$(openssl dgst -sha256 "$wintun" | awk '{print $NF}')
  [ "$actual" = "$wintun_sha256" ] || { echo "checksum mismatch for $wintun" >&2; exit 1; }
  unzip -q "$wintun"
  cp wintun/bin/amd64/wintun.dll "$out/"
  cp wintun/LICENSE.txt "$out/LICENSE-wintun.txt"
fi
