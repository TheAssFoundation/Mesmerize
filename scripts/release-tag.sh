#!/usr/bin/env bash
# Tag a Mesmerize release. Safe by construction: it never forces, never deletes, never touches component checkouts,
# and does nothing remote unless asked to and the destination is verified.
#
#   scripts/release-tag.sh VERSION             preflight only (default): every check, no tag, nothing pushed
#   scripts/release-tag.sh VERSION --tag       also create the annotated tag mesmerize-VERSION locally
#   scripts/release-tag.sh VERSION --publish   create the tag and push that one tag to origin, after you type the repository name
#
# Refused: an existing tag (local or remote), a tag on anything but origin's main, an origin that is not Mesmerize's
# authoritative repository, uncommitted tracked changes, failing patch series. To replace a published tag, the owner
# does it by hand; this script will not.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || MESMERIZE_ALIVE=1 exec "$(dirname "$0")/step" --verbose "Checking the release" -- bash "$0" "$@"   # never silent
EXPECT=${MESMERIZE_ORIGIN:-https://github.com/TheAssFoundation/Mesmerize.git}   # the fixture test overrides this
cd "$(dirname "$0")/.."
ver=${1:-}; mode=${2:-preflight}
case $ver in ''|-*) sed -n '2,12p' "$0"; exit 2;; esac
[[ $ver =~ ^[0-9]+(\.[0-9A-Za-z]+)*([+-][0-9A-Za-z.]+)?$ ]] || { echo "refused: '$ver' is not a version (example: 0.1.0)"; exit 1; }
case $mode in preflight|--tag|--publish) ;; *) echo "unknown option $mode"; exit 2;; esac
tag=mesmerize-$ver; no(){ echo "refused: $*"; exit 1; }
norm(){ local u=${1%.git}; u=${u#git@github.com:}; u=${u#ssh://git@github.com/}; u=${u#https://github.com/}; echo "${u,,}"; }
url=$(git remote get-url origin 2>/dev/null) || no "there is no remote named origin"
push=$(git remote get-url --push origin)
[ "$(norm "$url")" = "$(norm "$EXPECT")" ] && [ "$(norm "$push")" = "$(norm "$EXPECT")" ] || no "origin is $url (push $push), expected $EXPECT"
[ "$(git branch --show-current)" = main ] || no "not on main"
[ -z "$(git status --porcelain --untracked-files=no --ignore-submodules=all)" ] || no "tracked files have uncommitted changes"
git fetch -q origin main || no "cannot reach origin"
[ "$(git rev-parse HEAD)" = "$(git rev-parse FETCH_HEAD)" ] || no "HEAD is not origin's main (push or pull first; this script does neither)"
git rev-parse -q --verify "refs/tags/$tag" >/dev/null && no "tag $tag already exists locally"
[ -z "$(git ls-remote --tags origin "refs/tags/$tag")" ] || no "tag $tag already exists on origin"
if [ "${MESMERIZE_SKIP_SERIES:-0}" != 1 ]; then scripts/verify-patches.sh >/dev/null || no "a patch series fails (scripts/verify-patches.sh)"; fi
echo "preflight passed: $tag would mark $(git rev-parse --short=12 HEAD) on $url"
[ "$mode" = preflight ] && { echo "nothing was changed (preflight). Use --tag or --publish."; exit 0; }
git tag --annotate "$tag" --message "Mesmerize $ver"
echo "created local tag $tag"
[ "$mode" = --tag ] && exit 0
want=$(norm "$EXPECT"); want=${want##*/}
printf 'Type the repository name (%s) to push tag %s to %s: ' "$want" "$tag" "$push"
read -r answer || answer=''
[ "${answer,,}" = "$want" ] || { echo "not confirmed; the local tag $tag is kept, nothing was pushed"; exit 1; }
git push origin "refs/tags/$tag:refs/tags/$tag"      # no --force: the remote refuses to move an existing tag
echo "pushed $tag"
