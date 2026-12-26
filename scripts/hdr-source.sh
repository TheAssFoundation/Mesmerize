#!/usr/bin/env bash
# Rebuild the complete source of mesmerize-cosmic-hdr from this repository alone: fetch cosmic-hdr's four upstream
# branches at the recorded revisions and apply the tracked patch series (packaging/mesmerize-cosmic-hdr/*).
# Stops with an error if any patch is missing or does not apply, or if a result differs from packaging/series.tsv,
# so an unpatched upstream compositor can never be built by mistake.
#
#   scripts/hdr-source.sh NEWDIR [UPSTREAM]     UPSTREAM defaults to the URL in series.tsv; a local clone works offline
#
# Prints the makepkg line that builds the package from NEWDIR.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || MESMERIZE_ALIVE=1 exec "$(dirname "$0")/step" --capture --usual 60 "Rebuilding the HDR source from the patches" -- bash "$0" "$@"
M=$(cd "$(dirname "$0")/.." && pwd); D=${1:?new folder for the source repository}; test ! -e "$D"
declare -A ENV=([hdr-top]=COSMIC_HDR_TOP [hdr-cosmic-comp]=COSMIC_HDR_COMP [hdr-smithay]=COSMIC_HDR_SMITHAY [hdr-cosmic-settings]=COSMIC_HDR_SETTINGS)
git init -q "$D"; D=$(cd "$D" && pwd); line="COSMIC_HDR_REPO=file://$D"; declare -A NEW; found=0
while IFS=$'\t' read -r name url base dir local tree; do
  [ -n "${ENV[$name]:-}" ] || continue
  src=${2:-$url}
  git -C "$D" fetch -q "$src" "$base" 2>/dev/null || git -C "$D" fetch -q "$src" '+refs/heads/*:refs/remotes/up/*' || { echo "cannot fetch $base from $src"; exit 1; }
  git -C "$D" cat-file -e "$base^{commit}" || { echo "$name: base $base is not in $src"; exit 1; }
  git -C "$D" -c advice.detachedHead=false checkout -q --detach "$base"
  n=0
  for p in $(find "$M/$dir" -maxdepth 1 -name '[0-9][0-9][0-9][0-9]-*.patch' | sort); do
    n=$((n+1)); [ "$(basename "$p" | cut -d- -f1)" = "$(printf %04d $n)" ] || { echo "$name: patch numbering broken at $(basename "$p")"; exit 1; }
    git -C "$D" -c user.name="Mesmerize build" -c user.email=build@localhost -c commit.gpgsign=false am -q --keep-cr --committer-date-is-author-date "$p" \
      || { echo "$name: $(basename "$p") does not apply to $base"; exit 1; }
    NEW[$(head -1 "$p" | cut -d' ' -f2)]=$(git -C "$D" rev-parse HEAD)     # original commit id -> rebuilt commit id
  done
  [ $n -gt 0 ] || { echo "$name: no patches found in $dir"; exit 1; }
  [ "$(git -C "$D" rev-parse 'HEAD^{tree}')" = "$tree" ] || { echo "$name: result differs from the recorded tree $tree"; exit 1; }
  git -C "$D" branch -q -f "mesmerize/$name" HEAD
  found=$((found+1))
  echo "$name: $n patches on ${base:0:9}, tree matches"
done < "$M/packaging/series.tsv"
[ $found = 4 ] || { echo "not all four series were found in series.tsv"; exit 1; }
git -C "$D" checkout -q mesmerize/hdr-top
# The recipe names the four commits it is built from. Translate each to its rebuilt twin; a commit that is not one of
# the tracked patches is an error (the recipe would otherwise build something this repository does not hold).
R=$D/packaging/arch-mesmerize/PKGBUILD
for v in TOP COMP SMITHAY SETTINGS; do
  old=$(sed -n "s/^_[a-z]*=\${COSMIC_HDR_$v:-\([0-9a-f]\{40\}\)}$/\1/p" "$R")
  [ -n "$old" ] || { echo "the recipe has no default for COSMIC_HDR_$v"; exit 1; }
  [ -n "${NEW[$old]:-}" ] || { echo "the recipe builds COSMIC_HDR_$v=$old, which is not a commit of the tracked patch series"; exit 1; }
  line+=" COSMIC_HDR_$v=${NEW[$old]}"
done
echo "Build with (from a copy of packaging/mesmerize-cosmic-hdr):"
echo "  $line makepkg --cleanbuild"
