#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Package install/upgrade/rollback test in a throwaway pacman root (user namespace, no real root, nothing on
# the host changes), with a fresh-login readline check (readline-test.sh) after every step:
#   pkg-upgrade-test.sh STOCK_READLINE.pkg STOCK_COSMIC_TERMINAL.pkg MZ_READLINE_DIR MZ_TERMINAL_DIR MZ_REL2_DIR OUTDIR
# MZ_READLINE_DIR holds mesmerize-readline-*.pkg.tar.zst, MZ_TERMINAL_DIR mesmerize-cosmic-terminal-*.pkg.tar.zst,
# MZ_REL2_DIR both at pkgrel 2. Exits non-zero if a pacman step fails.
# Steps: 1 stock readline + cosmic-terminal, then /etc/inputrc edited locally (like a hand-edited system);
# 2 the Mesmerize packages replace readline and cosmic-terminal; 3 /etc/inputrc edited again, upgrade to
# pkgrel 2; 4 rollback: the stock packages replace the Mesmerize ones. OUTDIR must not exist.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || [ ! -x "${0%/*}/../../../scripts/step" ] || MESMERIZE_ALIVE=1 exec "${0%/*}/../../../scripts/step" --verbose "Testing package upgrades" -- bash "$0" "$@"
RL=$(readlink -f "$1"); CT=$(readlink -f "$2"); R1=$(readlink -f "$3"); T1=$(readlink -f "$4"); R2=$(readlink -f "$5"); OUT=$6
HERE=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
mkdir -p "$OUT"; OUT=$(readlink -f "$OUT")
W=$(mktemp -d /dev/shm/mz-pkgroot.XXXXXX); trap 'rm -rf -- "$W"' EXIT
ROOT=$W/root; mkdir -p "$ROOT/var/lib/pacman" "$W/cache" "$W/hooks"
# Own minimal config: local packages only, no repos, no DownloadUser (that user does not exist in the namespace).
printf '[options]\nArchitecture = %s\nSigLevel = Never\nLocalFileSigLevel = Optional\n' "$(pacman-conf Architecture | tr '\n' ' ')" > "$W/pacman.conf"
pac() {
  bwrap --unshare-user --uid 0 --gid 0 --unshare-net --die-with-parent --ro-bind / / --dev /dev --proc /proc \
    --tmpfs /tmp --bind "$W" "$W" --ro-bind "$RL" "$RL" --ro-bind "$CT" "$CT" --ro-bind "$R1" "$R1" --ro-bind "$T1" "$T1" --ro-bind "$R2" "$R2" \
    pacman --config "$W/pacman.conf" --root "$ROOT" --dbpath "$ROOT/var/lib/pacman" --cachedir "$W/cache" --hookdir "$W/hooks" \
      --logfile "$W/pacman.log" "$@"
}
tx() {
  pac --noscriptlet --nodeps --nodeps --noconfirm --noprogressbar "$@"; }
state() { # step name
  { echo "## $1"
    pac -Q | sed 's/^/installed: /'
    for f in /etc/inputrc /usr/lib/libreadline.so.8 /usr/bin/cosmic-term /etc/profile.d/mesmerize-readline.sh; do
      if [ -e "$ROOT$f" ]; then echo "file $f $(sha256sum < "$ROOT$f" | cut -c1-16) owner: $(pac -Qqo "$ROOT$f" 2>/dev/null || echo none)"
      else echo "file $f absent"; fi
    done
    echo "local edits kept in /etc/inputrc: $(grep -c '^# local edit' "$ROOT/etc/inputrc" || true)"
    ls "$ROOT/etc" | grep -E 'inputrc\.(pacnew|pacsave)' | sed 's/^/found: /' || true
  } >> "$OUT/states.txt"
  "$HERE/readline-test.sh" "$ROOT" "$OUT/login-$1.json" > /dev/null
  python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); print(sys.argv[2], "| ctrl-v+paste ran:", r["ctrl_v_then_paste"]["ran"], "garbage:", r["ctrl_v_then_paste"]["garbage"], "| multiline both/early:", r["multiline_paste"]["both_ran"], r["multiline_paste"]["ran_before_enter"], "| sigint 130:", r["sigint"]["rc_130"], "|", r["bindings"]["inputrc"], "| ~/.inputrc:", r["user_inputrc"]["completion_ignore_case_on"])' "$OUT/login-$1.json" "$1" | tee -a "$OUT/summary.txt"
}
mz() { ls "$1"/mesmerize-readline-*.pkg.tar.zst "$2"/mesmerize-cosmic-terminal-1*.pkg.tar.zst; }
tx -U "$RL" "$CT" > "$OUT/1-stock.log" 2>&1
echo '# local edit 1 (test)' >> "$ROOT/etc/inputrc"; state 1-stock
tx -U --ask=4 $(mz "$R1" "$T1") > "$OUT/2-mesmerize.log" 2>&1; state 2-mesmerize
echo '# local edit 2 (test)' >> "$ROOT/etc/inputrc"
tx -U $(mz "$R2" "$R2") > "$OUT/3-upgrade.log" 2>&1; state 3-upgrade
tx -U --ask=4 "$RL" "$CT" > "$OUT/4-rollback.log" 2>&1; state 4-rollback-to-stock
cp "$W/pacman.log" "$OUT/pacman.log"
cat "$OUT/states.txt"
