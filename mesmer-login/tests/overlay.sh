#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# overlay.sh DIR PACKAGE.pkg.tar.zst... : the /usr of these packages, for guest.sh
set -euo pipefail
d=$1; shift; mkdir -p "$d"
for p in "$@"; do bsdtar -C "$d" -xf "$p" usr; done
