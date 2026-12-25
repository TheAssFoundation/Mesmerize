#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# build-frame-pacing-client.sh OUT: needs wayland-scanner, a C compiler and wayland-protocols (or WAYLAND_PROTOCOLS=DIR,
# e.g. the "protocols" folder of the wayland-protocols crate).
set -eu
here=$(cd "$(dirname "$0")" && pwd); out=$(readlink -m "$1"); w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
p=${WAYLAND_PROTOCOLS:-$(pkg-config --variable=pkgdatadir wayland-protocols)}; src=
for x in stable/xdg-shell/xdg-shell:xdg-shell staging/fifo/fifo-v1:fifo staging/commit-timing/commit-timing-v1:commit-timing \
    stable/presentation-time/presentation-time:presentation-time staging/xdg-system-bell/xdg-system-bell-v1:xdg-system-bell \
    staging/xdg-toplevel-icon/xdg-toplevel-icon-v1:xdg-toplevel-icon staging/xdg-toplevel-tag/xdg-toplevel-tag-v1:xdg-toplevel-tag \
    staging/tearing-control/tearing-control-v1:tearing-control; do
    n=${x#*:}; wayland-scanner client-header "$p/${x%:*}.xml" "$w/$n.h"; wayland-scanner private-code "$p/${x%:*}.xml" "$w/$n.c"; src="$src $w/$n.c"
done
# shellcheck disable=SC2086
${CC:-cc} -O1 -w -I"$w" -o "$out" "$here/frame-pacing-client.c" $src $(pkg-config --cflags --libs wayland-client)
