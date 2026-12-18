#!/bin/sh
# Offline demo: every command here works without a device, emulator, Xcode or network and exits 0.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
bin="${PLATFORM_DEV_BIN:-$here/target/release/platform-dev}"
[ -x "$bin" ] || bin="${PLATFORM_DEV_BIN:-$here/target/debug/platform-dev}"
[ -x "$bin" ] || { echo "build first: cargo build --release --locked" >&2; exit 1; }

echo "== version"
"$bin" --version
echo "== targets"
"$bin" targets
echo "== doctor (first 12 lines)"
"$bin" doctor | head -n 12
echo "== skills"
"$bin" skill list
echo "== apple check (honest host report, exit 0)"
"$bin" apple check
echo "== apple sim list must refuse on non-macOS with exit 3"
set +e
"$bin" apple sim list >/dev/null 2>&1
code=$?
set -e
if [ "$(uname -s)" = Darwin ]; then
  echo "macOS host: apple sim list ran (exit $code)"
else
  [ "$code" -eq 3 ] || { echo "expected exit 3 on $(uname -s), got $code" >&2; exit 1; }
  echo "non-macOS host: apple sim list exited 3 as expected"
fi
echo "demo: OK"
