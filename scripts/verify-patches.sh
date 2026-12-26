#!/usr/bin/env bash
# Check that every tracked patch series applies, in order, to its recorded upstream revision and produces exactly the
# recorded source tree. Reads packaging/series.tsv. Changes nothing in this repository or in any checkout: each series
# is applied in a throw-away clone in RAM.
#
#   scripts/verify-patches.sh            all series, objects taken from the local checkouts (offline)
#   scripts/verify-patches.sh NAME...    only these series
#   scripts/verify-patches.sh --fetch    clone each upstream from its URL instead (proves a fresh machine can rebuild)
#   scripts/verify-patches.sh --apply NAME DIR   write the patched source of one series into the new folder DIR
#   scripts/verify-patches.sh --record NAME...   after adding a patch: store the new resulting tree in series.tsv, but only
#                                                if it equals the committed source of the local checkout (HEAD)
#
# Exit status 0 only if every selected series passes. A missing, misnumbered or failing patch is an error, never skipped.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || MESMERIZE_ALIVE=1 exec "$(dirname "$0")/step" --verbose "Checking the patches" -- bash "$0" "$@"   # never silent
M=$(cd "$(dirname "$0")/.." && pwd); T=$M/packaging/series.tsv
fetch=0; apply_to=''; want=(); record=0
while [ $# -gt 0 ]; do case $1 in
  --fetch) fetch=1;; --record) record=1;; --apply) want=("$2"); apply_to=$3; shift 2;; -h|--help) sed -n '2,14p' "$0"; exit 0;;
  -*) echo "unknown option $1" >&2; exit 2;; *) want+=("$1");; esac; shift; done
mkdir -p /tmp/opencode; W=$(mktemp -d /dev/shm/mz-series.XXXXXX 2>/dev/null || mktemp -d /tmp/opencode/mz-series.XXXXXX)
trap 'rm -rf -- "$W"' EXIT
bad=0; ran=0
fail(){ printf 'FAIL  %-22s %s\n' "$name" "$*"; bad=$((bad+1)); }
while IFS=$'\t' read -r name url base dir local tree; do
  case $name in ''|\#*) continue;; esac
  if [ ${#want[@]} -gt 0 ]; then case " ${want[*]} " in *" $name "*) ;; *) continue;; esac; fi
  ran=$((ran+1)); ok=1; n=0
  if [ "${dir#*::}" != "$dir" ]; then      # folder::file,file  = exactly these patches, in this order
    P=$M/${dir%%::*}; patches=()
    IFS=, read -ra names <<< "${dir#*::}"
    for f in "${names[@]}"; do [ -f "$P/$f" ] || { fail "listed patch $f is missing from ${dir%%::*}"; ok=0; break; }; patches+=("$P/$f"); n=$((n+1)); done
  else
    P=$M/$dir
    mapfile -t patches < <(find "$P" -maxdepth 1 -name '[0-9][0-9][0-9][0-9]-*.patch' | sort)
    [ ${#patches[@]} -gt 0 ] || { fail "no patches in $dir"; continue; }
    for p in "${patches[@]}"; do n=$((n+1)); b=$(basename "$p"); [ "${b%%-*}" = "$(printf %04d $n)" ] || { fail "patch numbering has a gap or duplicate at $b"; ok=0; break; }; done
  fi
  [ $ok = 1 ] || continue
  c=$W/$name
  if [ $fetch = 1 ] || [ ! -e "$M/$local/.git" ]; then
    [ $fetch = 1 ] || { fail "local checkout $local missing (use --fetch)"; continue; }
    git init -q "$c" && git -C "$c" fetch -q --depth 1 "$url" "$base" 2>"$W/err" || { fail "cannot fetch $base from $url: $(tail -1 "$W/err")"; continue; }
  else
    git clone -q --shared --no-checkout "$M/$local" "$c" 2>"$W/err" || { fail "clone: $(tail -1 "$W/err")"; continue; }
  fi
  git -C "$c" -c advice.detachedHead=false checkout -q --detach "$base" 2>"$W/err" || { fail "base $base not found: $(tail -1 "$W/err")"; continue; }
  for p in "${patches[@]}"; do
    if head -1 "$p" | grep -Eq '^From [0-9a-f]{40} '; then
      git -C "$c" -c user.name=verify -c user.email=verify@localhost -c commit.gpgsign=false am -q --keep-cr "$p" >"$W/err" 2>&1 || { ok=0; }
    else
      git -C "$c" apply --index "$p" >"$W/err" 2>&1 || { ok=0; }
    fi
    [ $ok = 1 ] || { fail "$(basename "$p") does not apply to $base: $(grep -m1 -E 'error|patch failed' "$W/err" || tail -1 "$W/err")"; break; }
  done
  [ $ok = 1 ] || continue
  got=$(git -C "$c" write-tree)
  if [ "$tree" = - ]; then printf 'APPLY %-22s %d patch(es) on %.9s, tree %s (no tree recorded)\n' "$name" "$n" "$base" "$got"
  elif [ "$got" != "$tree" ] && [ $record = 1 ]; then
    have=$(git -C "$M/$local" rev-parse 'HEAD^{tree}' 2>/dev/null || true)
    [ "$got" = "$have" ] || { fail "not recorded: the patches give tree $got, the checkout $local has ${have:-nothing}"; continue; }
    awk -F'\t' -v OFS='\t' -v n="$name" -v t="$got" '$1==n{$6=t}1' "$T" > "$T.new" && mv "$T.new" "$T"
    printf 'RECORD %-21s %d patch(es) on %.9s = tree %.12s (was %.12s)\n' "$name" "$n" "$base" "$got" "$tree"
  elif [ "$got" != "$tree" ]; then fail "applies, but the result is tree $got, recorded $tree"; continue
  else printf 'PASS  %-22s %d patch(es) on %.9s = tree %.12s\n' "$name" "$n" "$base" "$tree"; fi
  if [ -n "$apply_to" ]; then test ! -e "$apply_to"; mkdir -p "$apply_to"; git -C "$c" archive "$got" | tar -x -C "$apply_to"; echo "source written to $apply_to"; fi
  rm -rf "$c"
done < "$T"
[ $ran -gt 0 ] || { echo "no series selected" >&2; exit 2; }
echo "$ran series checked, $bad failed"; [ $bad = 0 ]
