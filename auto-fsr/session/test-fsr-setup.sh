#!/bin/sh
# mesmerize-fsr-setup against a pretend AMD (a folder), no network, no root: every way it can end.
set -eu
tool=$(dirname "$(readlink -f "$0")")/mesmerize-fsr-setup; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
src=$t/amd/Kits/FidelityFX; mkdir -p "$src/signedbin" "$src/docs" "$t/root"
printf 'pretend library' > "$src/signedbin/amd_fidelityfx_upscaler_vk.dll"; printf 'pretend terms' > "$src/docs/license.md"
good=$(sha256sum "$src/signedbin/amd_fidelityfx_upscaler_vk.dll" | cut -d' ' -f1)
sed "s/^LIB_SHA=.*/LIB_SHA=$good/" "$tool" > "$t/tool"; chmod +x "$t/tool"
run() { MESMERIZE_FSR_SOURCE="file://$t/amd" MESMERIZE_FSR_DIR="$t/root/fsr" "$@"; }
is() { [ "$2" = "$3" ] || { echo "FAILED $1: '$2' instead of '$3'"; exit 1; }; echo "ok $1"; }
code() { set +e; "$@" >"$t/out" 2>&1; c=$?; set -e; echo $c; }
is "status before: not installed" "$(code run "$t/tool" status)" 1
is "no terminal and no agreement: not asked, nothing fetched" "$(code run "$t/tool" </dev/null)" 3
[ ! -e "$t/root/fsr" ] && echo "ok nothing written without agreement"
is "a file that is not AMD's release is refused" "$(code run "$tool" --accept-amd-terms)" 6
[ ! -e "$t/root/fsr" ] && echo "ok nothing written after a wrong checksum"
is "agreed: installed" "$(code run "$t/tool" --accept-amd-terms)" 0
is "the library arrived" "$(cat "$t/root/fsr/amd_fidelityfx_upscaler_vk.dll")" "pretend library"
is "AMD's terms are beside it" "$(cat "$t/root/fsr/AMD-FidelityFX-SDK-2.4.0-license.md")" "pretend terms"
is "status after: intact" "$(code run "$t/tool" status)" 0
is "a second run fetches nothing" "$(code run "$t/tool" </dev/null)" 0
echo damaged > "$t/root/fsr/amd_fidelityfx_upscaler_vk.dll"
is "a damaged file is noticed" "$(code run "$t/tool" status)" 1
is "remove" "$(code run "$t/tool" remove)" 0
[ ! -e "$t/root/fsr" ] && echo "ok removed without a trace"
is "a source that is not https is refused" "$(code env MESMERIZE_FSR_SOURCE=http://example.invalid MESMERIZE_FSR_DIR="$t/root/fsr" "$t/tool" --accept-amd-terms)" 2
