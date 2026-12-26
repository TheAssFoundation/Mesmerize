#!/usr/bin/env bash
# Prepare local sources only. No package, login or publication steps.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || MESMERIZE_ALIVE=1 exec "$(dirname "$0")/step" --verbose "Preparing the sources" -- bash "$0" "$@"   # never silent
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
base=8653f82a0094894ef69c685923e5f78371b70f8c
tag=epoch-1.12.0
source_url=https://github.com/pop-os/cosmic-epoch.git
die() { printf 'Rustoleum: %s\n' "$*" >&2; exit 1; }
case "${1:-prepare}" in
    --check|prepare|--history-only) ;;
    *) die "Use --check, --history-only or no argument." ;;
esac
[[ "$(git rev-parse --show-toplevel)" == "$(pwd -P)" ]] || die 'Unexpected work tree.'
[[ "$(git rev-parse --verify "refs/tags/$tag^{commit}")" == "$base" ]] || die 'Unexpected Epoch base.'
[[ "$(git rev-parse "refs/tags/$tag")" == b3743c5a06c103a700597df7188edfa7caf322ba ]] || die 'Unexpected Epoch tag.'
git merge-base --is-ancestor "$base" HEAD || die 'The current branch has no Epoch base.'
git fsck --full
git ls-tree "$base" | awk '$1=="160000" {print $3"  "$4}' | diff -u docs/epoch-1.12.0-pins.txt -
[[ "$(wc -l < docs/epoch-1.12.0-pins.txt)" == 30 ]] || die 'Unexpected component count.'
printf 'Verified Epoch %s and the 30 recorded component pins.\n' "$base"
if [[ "${1:-}" == --check ]]; then
    printf 'Shallow checkout: %s\n' "$(git rev-parse --is-shallow-repository)"
    git submodule status
    exit 0
fi
if [[ "$(git rev-parse --is-shallow-repository)" == true ]]; then
    [[ "$(git remote get-url upstream)" == "$source_url" ]] || die 'Review the upstream URL.'
    git fetch --no-tags --unshallow upstream "refs/tags/$tag"
    [[ "$(git rev-parse --is-shallow-repository)" == false ]] || die 'Parent history is still shallow.'
    [[ "$(git rev-parse 'FETCH_HEAD^{commit}')" == "$base" ]] || die 'Fetched base mismatch.'
    git fsck --full
fi
[[ "${1:-}" != --history-only ]] || exit 0
# Component sources must be the ones Epoch names. The only accepted difference: the entry for simple-wrapper is gone
# (Epoch lists it in .gitmodules but pins no component for it).
want="$(git config --blob "$base:.gitmodules" --get-regexp '^submodule\..*\.(path|url)$' | grep -v '^submodule\.simple-wrapper\.')"
have="$(git config -f .gitmodules --get-regexp '^submodule\..*\.(path|url)$')"
[[ "$want" == "$have" ]] || die 'Review the changed submodule sources before setup.'
git ls-tree HEAD | awk '$1=="160000" {print $3"  "$4}' | diff -u docs/epoch-1.12.0-pins.txt -
git diff --quiet --cached --ignore-submodules=none -- .gitmodules || die 'Review staged submodule metadata first.'
while read -r object component; do
    [[ "$(git rev-parse ":$component")" == "$object" ]] || die "Review staged change in $component."
    if [[ -e "$component/.git" ]]; then
        [[ "$(git -C "$component" rev-parse HEAD)" == "$object" ]] || die "Preserving local branch at $component."
        [[ -z "$(git -C "$component" status --porcelain)" ]] || die "Preserving local edits in $component."
    fi
done < docs/epoch-1.12.0-pins.txt
git submodule update --init --recursive --jobs 3
while read -r object component; do
    [[ -e "$component/.git" && "$(git -C "$component" rev-parse HEAD)" == "$object" ]] || die "$component did not match the pin."
done < docs/epoch-1.12.0-pins.txt
status="$(git submodule status --recursive)"
if grep -Eq '^[-+U]' <<< "$status"; then die 'Some submodules need review.'; fi
printf 'Local sources ready in %s\n' "$PWD"
printf 'All 30 components match. No build, login changes or publishing performed.\n'
