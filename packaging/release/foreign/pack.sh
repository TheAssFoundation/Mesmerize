#!/bin/bash
# Make the one package of a system from what build.sh compiled:  pack.sh fedora|ubuntu VERSION RELEASE_DIR
# RELEASE_DIR is dist-local/release/VERSION: its pkgs/ (the Arch release) gives the parts without machine code,
# RELEASE_DIR/SYSTEM/pkgs the compiled ones; the .rpm or .deb lands in RELEASE_DIR/SYSTEM. Runs on the desktop (podman).
set -euo pipefail
sys=$1 ver=$2 rel=$(readlink -f "$3"); here=$(dirname "$(readlink -f "$0")"); repo=$(readlink -f "$here/../../..")
R=/dev/shm/mz-rel-$sys; P=(podman --root "$R/store" --runroot "$R/run")
rm -rf "$R/work/arch-any"; mkdir -p "$R/work/arch-any"; cp -L "$rel"/pkgs/*-any.pkg.tar* "$R/work/arch-any/"    # the release's files are links
"${P[@]}" run --rm --userns=keep-id --user "$(id -u)" -e HOME=/work/home -v "$repo:/repo:ro" -v "$R/work:/work" -v "$rel/$sys:/out" -v "$R/work/arch-any:/arch:ro" \
  mz-$sys-build python3 /repo/packaging/release/foreign/pack.py "$sys" "$ver" /out /arch
