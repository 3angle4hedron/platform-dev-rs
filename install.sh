#!/bin/sh
# Install platform-dev: the `platform-dev` binary (Rust -> ~/.local/bin) and its five skills
# (-> ~/.agents/skills/engineering/platform-dev/<name>/SKILL.md). Safe to run again;
# PREFIX overrides ~/.local, SKILLS_DIR overrides the skills root.
#
# With Rust (cargo) it builds from this checkout. Without cargo, or when the build fails, it
# downloads the prebuilt Linux x86_64 binary of this version from the GitHub release and checks
# it against the release's SHA256SUMS before installing it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
prefix=${PREFIX:-$HOME/.local}
skills_root=${SKILLS_DIR:-$HOME/.agents/skills/engineering/platform-dev}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -n 1)

prebuilt() {
  [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || {
    echo "no prebuilt binary for $(uname -sm): install Rust (rustup.rs) and run again" >&2
    exit 1
  }
  command -v curl >/dev/null || { echo "missing: curl (or install Rust to build instead)" >&2; exit 1; }
  url="https://github.com/Lobotomy-Labs/platform-dev-rs/releases/download/v$version"
  dir=$(mktemp -d)
  trap 'rm -rf "$dir"' EXIT
  curl -fsSL -o "$dir/platform-dev-x86_64-linux" "$url/platform-dev-v$version-x86_64-linux"
  curl -fsSL -o "$dir/SHA256SUMS.txt" "$url/SHA256SUMS.txt"
  (cd "$dir" && grep ' platform-dev-v.*-x86_64-linux$' SHA256SUMS.txt | sha256sum -c -) >/dev/null || {
    echo "checksum mismatch: not installing" >&2
    exit 1
  }
  chmod 755 "$dir/platform-dev-x86_64-linux"
  bin="$dir/platform-dev-x86_64-linux"
}

if command -v cargo >/dev/null 2>&1; then
  if cargo build --release --locked --manifest-path "$here/Cargo.toml" --bin platform-dev; then
    bin="$here/target/release/platform-dev"
  elif [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] && command -v curl >/dev/null; then
    echo "the build failed: using the prebuilt binary of this version instead" >&2
    prebuilt
  else
    exit 1
  fi
else
  prebuilt
fi

mkdir -p "$prefix/bin"
cp "$bin" "$prefix/bin/platform-dev"
chmod 755 "$prefix/bin/platform-dev"
echo "installed: $prefix/bin/platform-dev ($version)"

for p in android apple windows linux all-hardware-release; do
  src="$here/skills/$p/SKILL.md"
  [ -f "$src" ] || { echo "missing skill source: $src" >&2; exit 1; }
  mkdir -p "$skills_root/$p"
  cp "$src" "$skills_root/$p/SKILL.md"
  echo "installed skill: $skills_root/$p/SKILL.md"
done

if [ -f "$here/plugin/plugin.yaml" ]; then
  hermes_home=${HERMES_HOME:-$HOME/.lobotomy}
  desktop_dir=${PLATFORM_DEV_DESKTOP_PLUGINS:-$hermes_home/desktop-plugins}
  plugin_dst="$hermes_home/plugins/phone"
  mkdir -p "$plugin_dst/dashboard/dist" "$plugin_dst/desktop"
  cp "$here/plugin/plugin.yaml" "$here/plugin/__init__.py" "$here/plugin/phone.py" "$plugin_dst/"
  cp "$here/plugin/dashboard/manifest.json" "$here/plugin/dashboard/plugin_api.py" "$plugin_dst/dashboard/"
  cp "$here/plugin/dashboard/dist/index.js" "$plugin_dst/dashboard/dist/"
  cp "$here/plugin/desktop/plugin.js" "$plugin_dst/desktop/"
  echo "installed plugin: $plugin_dst"
  mkdir -p "$desktop_dir/phone"
  cp "$here/plugin/desktop/plugin.js" "$desktop_dir/phone/plugin.js"
  echo "installed desktop plugin: $desktop_dir/phone/plugin.js"
  if command -v lobotomy >/dev/null 2>&1; then
    lobotomy plugins enable phone >/dev/null 2>&1 || true
  fi
fi
