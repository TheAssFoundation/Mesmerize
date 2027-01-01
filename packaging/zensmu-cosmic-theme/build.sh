#!/bin/bash
# build.sh OUTDIR: builds zensmu-gui from upstream commit 6f2a8fe with 0001 applied, runs its tests, copies the binary to OUTDIR.
# Run it with ram_scope: "build" in the sandbox (builds are not done on the drive). Upstream: github.com/brauliobo/zensmu (MIT).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="${1:?usage: build.sh OUTDIR}"
base=6f2a8fe9df909cc1ec70e0c5adcc6f31a8f2c7ea
src="$(mktemp -d "${TMPDIR:-/ram}/zensmu-src.XXXXXX")"
trap 'rm -rf -- "$src"' EXIT
git clone -q https://github.com/brauliobo/zensmu.git "$src/zensmu"
git -C "$src/zensmu" checkout -q "$base"
test "$(git -C "$src/zensmu" rev-parse HEAD)" = "$base"
git -C "$src/zensmu" apply "$here/0001-follow-the-cosmic-desktop-theme.patch"
cd "$src/zensmu"
cargo test -p zensmu-gui --no-fail-fast
cargo build --release -p zensmu-gui --bin zensmu-gui
mkdir -p "$out"
cp target/release/zensmu-gui "$out/zensmu-gui"
sha256sum "$out/zensmu-gui"
