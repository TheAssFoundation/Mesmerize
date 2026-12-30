#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Compile the parts of the desktop inside another Linux system, with the same recipes as on Arch.
#
#   build.sh fedora|ubuntu OUT [NAME...]        all of recipes.list, or the named ones
#
# OUT gets pkgs/ (one file per part), logs/ and done/NAME: a part that is done is skipped, so the run can be stopped
# (a restart of the computer included) and started again. A part that fails is reported and the next one is tried.
# Everything else is in RAM under /dev/shm/mz-rel-SYSTEM (podman's store, sources, build trees) and is rebuilt when gone.
# Runs on the desktop: a container of another system cannot be started inside AssCode's sandbox. The compile is held
# to 40 GiB of memory by podman (MEMORY=) and to the processors CPUS names (a list as 2-15,18-31; all when empty); stop it with `podman --root /dev/shm/mz-rel-SYSTEM/store --runroot /dev/shm/mz-rel-SYSTEM/run stop mz-build-SYSTEM`. Written with AI assistance (Claude).
set -euo pipefail
sys=${1:?fedora or ubuntu}; out=$(readlink -m "${2:?output folder}"); shift 2
here=$(dirname "$(readlink -f "$0")"); repo=$(readlink -f "$here/../../..")
R=/dev/shm/mz-rel-$sys; mkdir -p "$R"/{store,run,work} "$out"/{pkgs,logs,done}
[ "$(findmnt -T "$R" -n -o FSTYPE)" = tmpfs ] || { echo "$R is not in RAM" >&2; exit 2; }
P=(podman --root "$R/store" --runroot "$R/run"); img=mz-$sys-build
if ! "${P[@]}" image exists $img; then
  echo "=== making the build system $(date +%T)"
  "${P[@]}" rm -f mz-setup > /dev/null 2>&1 || true
  "${P[@]}" run --name mz-setup -v "$here:/foreign:ro" "$(sed -n 's/^FROM //p' "$here/$sys.setup")" bash -ec "sed 1d /foreign/$sys.setup | bash -e" > "$out/logs/setup.log" 2>&1 || { tail -30 "$out/logs/setup.log"; exit 1; }
  "${P[@]}" commit -q mz-setup $img > /dev/null; "${P[@]}" rm mz-setup > /dev/null
fi
[ $# -gt 0 ] && names=("$@") || mapfile -t names < <(grep -v '^#' "$here/recipes.list" | awk 'NF {print $1}')
failed=()
for n in "${names[@]}"; do
  d=${n//\//_}; [ -e "$out/done/$d" ] && { echo "--- $n: done before"; continue; }
  read -r -a set <<< "$(awk -v n="$n" '$1 == n {$1 = ""; print}' "$here/recipes.list")"
  echo "=== $n $(date +%T)"
  if "${P[@]}" run --rm --name "mz-build-$sys" --memory "${MEMORY:-40g}" ${CPUS:+--cpuset-cpus "$CPUS"} --userns=keep-id --user "$(id -u)" -e JOBS="${JOBS:-12}" ${RECIPE_FROM:+-e RECIPE_FROM="$RECIPE_FROM"} -v "$repo:/repo:ro" -v "$R/work:/work" -v "$out:/out" \
       $img bash /repo/packaging/release/foreign/in-container.sh "$n" "${set[@]}" > "$out/logs/$d.console.log" 2>&1; then
    : > "$out/done/$d"; echo "    built"
  else
    failed+=("$n"); echo "    FAILED:"; grep -E "error(\[|:)|ERROR|not found|No such file|could not" "$out/logs/$d.console.log" | tail -6 || true   # no such line must not end the whole run
  fi
done
echo "=== end $(date +%T): $(ls "$out/done" | wc -l) done, ${#failed[@]} failed: ${failed[*]:-}"
[ ${#failed[@]} = 0 ]
