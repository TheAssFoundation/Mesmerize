#!/bin/bash
# Part of Mesmerize. GPL-3.0-or-later. arch-update reads this first; the settings are upstream's, unchanged.
mz_lib=${ARCH_UPDATE_UPSTREAM_LIBDIR:-/usr/share/arch-update/lib}
source "${mz_lib}/config.sh"
# No colour codes in a file or a pipe.
[ -t 1 ] || no_color=true
