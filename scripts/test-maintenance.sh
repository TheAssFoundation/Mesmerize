#!/usr/bin/env bash
# Tests of the maintenance scripts against throw-away Git fixtures in RAM. Touches neither this repository's refs nor
# any remote. Run after changing scripts/release-tag.sh, scripts/verify-patches.sh or the retired upstream scripts.
set -uo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || MESMERIZE_ALIVE=1 exec "$(dirname "$0")/step" --verbose "Testing the maintenance scripts" -- bash "$0" "$@"   # never silent
M=$(cd "$(dirname "$0")/.." && pwd); mkdir -p /tmp/opencode
W=$(mktemp -d /dev/shm/mz-maint.XXXXXX 2>/dev/null || mktemp -d /tmp/opencode/mz-maint.XXXXXX); trap 'rm -rf -- "$W"' EXIT
pass=0; fail=0
ok(){ pass=$((pass+1)); echo "PASS $1"; }; bad(){ fail=$((fail+1)); echo "FAIL $1"; }
expect(){ # name wanted-status wanted-text command...
  local name=$1 st=$2 txt=$3; shift 3; local out; out=$("$@" 2>&1); local got=$?
  if [ $got -eq $st ] && grep -q -- "$txt" <<<"$out"; then ok "$name"; else bad "$name (status $got, output: $(tail -1 <<<"$out"))"; fi; }
G(){ git -c user.name=t -c user.email=t@localhost -c commit.gpgsign=false -c init.defaultBranch=main "$@"; }

# ---- fixture: a bare "authoritative" remote and a clone that carries the scripts
G init -q --bare "$W/remote.git"; G init -q "$W/work"; cd "$W/work"
mkdir -p scripts packaging; cp -L "$M/scripts/release-tag.sh" "$M/scripts/verify-patches.sh" "$M/scripts/step" scripts/
echo one > file; G add -A; G commit -qm one; G remote add origin "$W/remote.git"; G push -q origin main
export MESMERIZE_ORIGIN="$W/remote.git" MESMERIZE_SKIP_SERIES=1
R=scripts/release-tag.sh; tags(){ git ls-remote --tags origin | wc -l; }
expect "preflight changes nothing" 0 "nothing was changed" $R 0.1.0
[ -z "$(git tag)" ] && [ "$(tags)" = 0 ] && ok "preflight left no tag anywhere" || bad "preflight left a tag"
expect "--tag creates only a local tag" 0 "created local tag" $R 0.1.0 --tag
[ "$(git tag)" = mesmerize-0.1.0 ] && [ "$(tags)" = 0 ] && ok "local tag exists, remote untouched" || bad "tag state after --tag"
expect "existing local tag is refused" 1 "already exists locally" $R 0.1.0 --publish
expect "publish without the typed name pushes nothing" 1 "not confirmed" bash -c "echo no | $R 0.2.0 --publish"
[ "$(tags)" = 0 ] && ok "remote still has no tags" || bad "remote got a tag without confirmation"
git tag -d mesmerize-0.2.0 >/dev/null
expect "publish with the typed name pushes one tag" 0 "pushed mesmerize-0.2.0" bash -c "echo remote | $R 0.2.0 --publish"
before=$(git ls-remote origin refs/tags/mesmerize-0.2.0)
git tag -d mesmerize-0.2.0 >/dev/null
expect "a tag that exists on the remote is refused" 1 "already exists on origin" bash -c "echo remote | $R 0.2.0 --publish"
[ "$(git ls-remote origin refs/tags/mesmerize-0.2.0)" = "$before" ] && ok "published tag was not moved" || bad "published tag moved"
echo two >> file; expect "uncommitted changes are refused" 1 "uncommitted" $R 0.3.0; git checkout -q file
echo three > f2; G add -A; G commit -qm three
expect "a commit that is not on origin is refused" 1 "not origin's main" $R 0.3.0; G push -q origin main
G checkout -q -b side; expect "another branch is refused" 1 "not on main" $R 0.3.0; G checkout -q main
expect "a bad version is refused" 1 "not a version" $R 'v1;rm'
G remote set-url origin "$W/elsewhere.git"; expect "a different origin is refused" 1 "expected" $R 0.3.0
G remote set-url origin "$W/remote.git"; G remote set-url --push origin "$W/elsewhere.git"
expect "a different push destination is refused" 1 "expected" $R 0.3.0
G remote set-url --push origin "$W/remote.git"
main_before=$(git ls-remote origin refs/heads/main)
for s in "$M"/docs/upstream-github/scripts/*.sh; do expect "retired upstream $(basename "$s") refuses to run" 1 "retired upstream script" bash "$s" 9.9.9; done
[ "$(git ls-remote origin refs/heads/main)" = "$main_before" ] && ok "remote main unchanged by all of the above" || bad "remote main changed"
unset MESMERIZE_ORIGIN MESMERIZE_SKIP_SERIES

# ---- fixture: patch series
cd "$W"; G init -q up; cd up; printf 'a\nb\nc\n' > f; G add -A; G commit -qm base; base=$(git rev-parse HEAD)
printf 'a\nB\nc\n' > f; G commit -qam p1; printf 'a\nB\nC\n' > f; G commit -qam p2; tree=$(git rev-parse 'HEAD^{tree}')
mk(){ rm -rf "$W/repo"; mkdir -p "$W/repo/scripts" "$W/repo/packaging/s"; cp -L "$M/scripts/verify-patches.sh" "$M/scripts/step" "$W/repo/scripts/"; cp -r "$W/up" "$W/repo/up"
      G -C "$W/up" format-patch -q -o "$W/repo/packaging/s" "$base"; printf 's\tfile://%s\t%s\tpackaging/s\tup\t%s\n' "$W/up" "$base" "${1:-$tree}" > "$W/repo/packaging/series.tsv"; }
V(){ "$W/repo/scripts/verify-patches.sh" "$@"; }
mk; expect "a good series passes" 0 "PASS  s" V
mk; expect "a good series passes from the URL (--fetch)" 0 "PASS  s" V --fetch
mk; rm "$W"/repo/packaging/s/0001-*; expect "a missing patch is an error" 1 "numbering" V
mk; rm "$W"/repo/packaging/s/*; expect "an empty series is an error" 1 "no patches" V
mk; cd "$W/repo/packaging/s"; mv 0001-* x; mv 0002-* 0001-p2.patch; mv x 0002-p1.patch; expect "patches in the wrong order are an error" 1 "does not apply" V
mk 4b825dc642cb6eb9a060e54bf8d69288fbee4904; expect "a result that differs from the recorded tree is an error" 1 "recorded" V
mk; sed -i 's/^-b$/-X/' "$W"/repo/packaging/s/0001-*; expect "a patch for other source is an error" 1 "does not apply" V
mk; sed -i "s/$base/1111111111111111111111111111111111111111/" "$W/repo/packaging/series.tsv"; expect "an unknown base revision is an error" 1 "not found" V
mk; rm -rf "$W/o"; expect "--apply writes the patched source" 0 "source written" V --apply s "$W/o"; [ "$(cat "$W/o/f")" = $'a\nB\nC' ] && ok "written source is the patched one" || bad "written source"
echo "$pass passed, $fail failed"; [ $fail = 0 ]
