#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Package install/upgrade/removal test in a throwaway pacman root (user namespace, no real root, nothing on
# the host changes), with a fresh-login readline check (readline-test.sh) after every step:
#   pkg-upgrade-test.sh STOCK_READLINE.pkg STOCK_COSMIC_TERMINAL.pkg MZ_DIR_REL1 MZ_DIR_REL2 OUTDIR
# Steps: 1 stock readline + cosmic-terminal; 2 Mesmerize packages replace cosmic-terminal; 3 upgrade to
# pkgrel 2; 4 readline reinstalled over a locally edited /etc/inputrc (stand-in for a readline update);
# 5 Mesmerize packages removed. OUTDIR must not exist.
set -euo pipefail
RL=$(readlink -f "$1"); CT=$(readlink -f "$2"); R1=$(readlink -f "$3"); R2=$(readlink -f "$4"); OUT=$5
HERE=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
mkdir -p "$OUT"; OUT=$(readlink -f "$OUT")
W=$(mktemp -d /dev/shm/mz-pkgroot.XXXXXX); trap 'rm -rf -- "$W"' EXIT
ROOT=$W/root; mkdir -p "$ROOT/var/lib/pacman" "$W/cache" "$W/hooks"
# Own minimal config: local packages only, no repos, no DownloadUser (that user does not exist in the namespace).
printf '[options]\nArchitecture = %s\nSigLevel = Never\nLocalFileSigLevel = Optional\n' "$(pacman-conf Architecture | tr '\n' ' ')" > "$W/pacman.conf"
pac() {
  bwrap --unshare-user --uid 0 --gid 0 --unshare-net --die-with-parent --ro-bind / / --dev /dev --proc /proc \
    --tmpfs /tmp --bind "$W" "$W" --ro-bind "$RL" "$RL" --ro-bind "$CT" "$CT" --ro-bind "$R1" "$R1" --ro-bind "$R2" "$R2" \
    pacman --config "$W/pacman.conf" --root "$ROOT" --dbpath "$ROOT/var/lib/pacman" --cachedir "$W/cache" --hookdir "$W/hooks" \
      --logfile "$W/pacman.log" "$@"
}
tx() { pac --noscriptlet --nodeps --nodeps --noconfirm --noprogressbar "$@"; }
state() { # step name
  { echo "## $1"
    pac -Q | sed 's/^/installed: /'
    for f in /etc/inputrc /etc/profile.d/mesmerize-readline.sh /usr/share/mesmerize/readline/inputrc /usr/bin/cosmic-term; do
      if [ -e "$ROOT$f" ]; then echo "file $f $(sha256sum < "$ROOT$f" | cut -c1-16) owner: $(pac -Qqo "$ROOT$f" 2>/dev/null || echo none)"
      else echo "file $f absent"; fi
    done
    ls "$ROOT/etc" | grep -E 'inputrc\.(pacnew|pacsave)' | sed 's/^/found: /' || true
  } >> "$OUT/states.txt"
  "$HERE/readline-test.sh" "$ROOT" "$OUT/login-$1.json" > /dev/null
  python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); print(sys.argv[2], "| ctrl-v+paste ran:", r["ctrl_v_then_paste"]["ran"], "garbage:", r["ctrl_v_then_paste"]["garbage"], "| multiline both/early:", r["multiline_paste"]["both_ran"], r["multiline_paste"]["ran_before_enter"], "| sigint 130:", r["sigint"]["rc_130"], "|", r["bindings"]["inputrc"], "| ~/.inputrc:", r["user_inputrc"]["completion_ignore_case_on"])' "$OUT/login-$1.json" "$1" | tee -a "$OUT/summary.txt"
}
mz() { ls "$1"/mesmerize-cosmic-terminal-1*.pkg.tar.zst "$1"/mesmerize-readline-defaults-1*.pkg.tar.zst; }
tx -U "$RL" "$CT" > "$OUT/1-stock.log" 2>&1; state 1-stock
tx -U --ask=4 $(mz "$R1") > "$OUT/2-mesmerize.log" 2>&1; state 2-mesmerize
tx -U $(mz "$R2") > "$OUT/3-upgrade.log" 2>&1; state 3-upgrade
echo '# local edit (test)' >> "$ROOT/etc/inputrc"
tx -U "$RL" > "$OUT/4-readline.log" 2>&1; state 4-readline-reinstalled
tx -R mesmerize-cosmic-terminal mesmerize-readline-defaults > "$OUT/5-remove.log" 2>&1; state 5-removed
cp "$W/pacman.log" "$OUT/pacman.log"
cat "$OUT/states.txt"
