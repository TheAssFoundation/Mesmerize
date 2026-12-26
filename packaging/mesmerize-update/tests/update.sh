#!/bin/bash
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
# Tests of update-lib/system-upgrade with stand-ins for reflector, snapper and pacman, in a private file system (bwrap).
set -uo pipefail
H=$(cd "$(dirname "$0")/.." && pwd); W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT; bad=0
mkdir -p "$W"/{bin,log,lib,etc/pacman.d,etc/xdg/reflector,etc/snapper/configs}
printf -- '--protocol https\n--save /etc/pacman.d/mirrorlist\n' > "$W/etc/xdg/reflector/reflector.conf"; : > "$W/etc/snapper/configs/root"
cat > "$W/bin/reflector" <<'X'
#!/bin/bash
echo "reflector $*" >> /var/log/calls; case $MODE in slow) echo part > "${@: -1}"; sleep 60;; bad) echo 'error: no network'; exit 1;; empty) : > "${@: -1}";; *) echo 'Server = https://new.example/$repo' > "${@: -1}";; esac
X
printf '#!/bin/bash\necho "snapper $*" >> /var/log/calls; [ "$SNAP" != bad ]\n' > "$W/bin/snapper"
printf '#!/bin/bash\n[ "$1" = -Qq ] && exit 1\necho "pacman $*" >> /var/log/calls; echo ":: Synchronizing package databases..."\n' > "$W/bin/pacman"
chmod +x "$W"/bin/*
run() { # MODE ARGS: a week-old list, then system-upgrade
  : > "$W/log/calls"; rm -rf "$W/lib/mesmerize"; echo 'Server = https://old.example' > "$W/etc/pacman.d/mirrorlist"
  touch -d "${AGE:-8 days ago}" "$W/etc/pacman.d/mirrorlist"; local m=$1; shift
  bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp --bind "$W/log" /var/log --bind "$W/lib" /var/lib --bind "$W/etc" /etc \
    --ro-bind "$H" /mnt --ro-bind "$W/bin" /opt --setenv PATH /opt:/usr/bin --setenv MESMERIZE_STEP "${STEP:-/mnt/mesmerize-step}" \
    --setenv LANG C.UTF-8 --setenv MODE "$m" --setenv SNAP "${SNAP:-}" --unshare-user --uid 0 --gid 0 \
    bash /mnt/update-lib/system-upgrade "$@" -Syu > "$W/out" 2>&1; st=$?; }
ok() { if eval "$2"; then echo "PASS  $1"; else echo "FAIL  $1"; sed 's/^/      /' "$W/out"; bad=$((bad+1)); fi; }
list() { cat "$W/etc/pacman.d/mirrorlist"; }; calls() { cat "$W/log/calls"; }
run good; ok 'mirrors: a new list replaces a week-old one' '[[ $(list) = *new.example* && $st = 0 ]]'
ok 'snapshot is taken before the packages' '[[ $(calls) = *reflector*snapper*pacman\ -Syu* ]]'
ok 'nothing left beside the list' '[ "$(ls "$W/etc/pacman.d")" = mirrorlist ]'
AGE='1 day ago' run good; ok 'mirrors: a recent list is left alone' '[[ $(calls) != *reflector* && $(list) = *old.example* ]]'
AGE='1 day ago' run good --mirrors; ok 'mirrors: --mirrors looks anyway' '[[ $(list) = *new.example* ]]'
s=$SECONDS; run slow; t=$((SECONDS-s))
ok "mirrors: given up after 15 s (whole run $t s), old list kept, update continues" '[[ $(list) = *old.example* && $(calls) = *pacman\ -Syu* && $st = 0 && $t -ge 15 && $t -le 19 ]]'
ok 'and says so in one line' '[ "$(grep -c "took too long, keeping the old list" "$W/out")" = 1 ]'
ok 'unfinished list removed' '[ "$(ls "$W/etc/pacman.d")" = mirrorlist ]'
run bad; ok 'mirrors: no network, error shown, old list kept, update continues' '[[ $(list) = *old.example* && $(cat "$W/out") = *"no network"* && $(calls) = *pacman\ -Syu* ]]'
run empty; ok 'mirrors: an empty answer never replaces the list' '[[ $(list) = *old.example* && $(calls) = *pacman\ -Syu* ]]'
SNAP=bad run good; ok 'snapshot fails: said, update continues' '[[ $(cat "$W/out") = *"without a snapshot"* && $(calls) = *pacman\ -Syu* ]]'
STEP=/nowhere run good; ok 'without the wrapper: plain pacman' '[[ $(calls) = *pacman\ -Syu* && $st = 0 ]]'
echo "$bad failed"; [ $bad = 0 ]
