#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Fresh-login readline test in a private root:
#   readline-test.sh LAYER OUT.json
# LAYER is a directory laid over the real /etc and /usr (read-only overlays, nothing on the host
# changes): put the /etc/inputrc to test in LAYER/etc/inputrc and, for the Mesmerize case, the library
# (LAYER/usr/lib/libreadline.so.8*) or a whole installed package root. The shell gets a
# private HOME with a ~/.inputrc of its own (completion-ignore-case on, plus USER_INPUTRC_EXTRA if set),
# no network and its own /tmp.
set -euo pipefail
LAYER=$(readlink -f "$1"); OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
[ -r "$LAYER/etc/inputrc" ] || { echo "no $LAYER/etc/inputrc" >&2; exit 1; }
mkdir -p "$LAYER/usr"
H=$(mktemp -d /dev/shm/mz-rl-home.XXXXXX); trap 'rm -rf -- "$H"' EXIT
{ echo 'set completion-ignore-case on'; [ -n "${USER_INPUTRC_EXTRA:-}" ] && printf '%s\n' "$USER_INPUTRC_EXTRA"; } > "$H/.inputrc"
bwrap --unshare-all --die-with-parent --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp \
  --overlay-src /etc --overlay-src "$LAYER/etc" --ro-overlay /etc \
  --overlay-src /usr --overlay-src "$LAYER/usr" --ro-overlay /usr \
  --bind "$H" /tmp/home --ro-bind "$HERE/readline-pty.py" /tmp/readline-pty.py \
  /usr/bin/python3 -I /tmp/readline-pty.py /tmp/home > "$OUT"
cat "$OUT"
