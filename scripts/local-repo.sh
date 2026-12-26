#!/bin/bash
# The local [mesmerize] package repository: a folder pacman reads like any other repository.
# Usage: scripts/local-repo.sh FILE.pkg.tar.zst...   add or update packages, then "sudo pacman -Syu" installs them
#        scripts/local-repo.sh --installed           add the file of every installed Mesmerize package that is on disk
# Nothing is signed or published: for this machine only. Older versions stay in the folder for going back.
set -euo pipefail
R=${MESMERIZE_REPO:-/srv/mesmerize}; M=$(cd "$(dirname "$0")/.." && pwd)
[ -d "$R" ] && [ -w "$R" ] || { echo "$R is missing or not writable"; exit 1; }
f=()
if [ "${1:-}" = --installed ]; then
  while read -r n v; do
    case $n in mesmerize-*|cosmic-ext-flux-git|cosmic-ext-applet-clippy-land|gtk-nocsd-git|arch-update|asscode|assaurus|ass-reconnect|bark-and-bake|fabgui) ;; *) continue ;; esac
    p=$(find "$M" "$HOME/Documents" "$HOME/projects" "$HOME/.cache/paru" "$HOME/.cache/leave-cachy" /var/cache/pacman/pkg -name "$n-$v-*.pkg.tar.zst" -print -quit 2>/dev/null || true)
    if [ -n "$p" ]; then f+=("$p"); else echo "no package file found: $n $v (stays installed, not in the repository)"; fi
  done < <(pacman -Q) # not -Qm: once the repository exists, its own packages no longer count as foreign
else f=("$@"); fi
[ ${#f[@]} -gt 0 ] || { echo "nothing to add"; exit 1; }
a=(); for p in "${f[@]}"; do b=$R/$(basename "$p"); [ "$p" -ef "$b" ] || cp -- "$p" "$b"; chmod 644 "$b"; a+=("$b"); done
repo-add -q "$R/mesmerize.db.tar.gz" "${a[@]}"
echo "$(bsdtar -tf "$R/mesmerize.db.tar.gz" | grep -c '/desc$') packages in $R"
