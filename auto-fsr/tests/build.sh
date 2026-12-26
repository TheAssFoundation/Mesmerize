#!/bin/sh
# build.sh OUT_DIR: the test client. PROTOCOLS: wayland-protocols folder, where the package is not installed
set -e; cd "$(dirname "$0")"; P=${PROTOCOLS:-$(pkg-config --variable=pkgdatadir wayland-protocols)}; mkdir -p "$1"
for p in stable/xdg-shell/xdg-shell stable/viewporter/viewporter; do b=$(basename $p); wayland-scanner client-header $P/$p.xml "$1/$b.h"; wayland-scanner private-code $P/$p.xml "$1/$b.c"; done
cc -O2 -Wall -fopenmp -I"$1" lowres-client.c "$1/xdg-shell.c" "$1/viewporter.c" -o "$1/lowres-client" $(pkg-config --libs wayland-client) -lm
