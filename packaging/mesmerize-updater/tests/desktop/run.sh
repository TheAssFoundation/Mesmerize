#!/bin/bash
# Pictures of the window in an invisible private desktop (Mesmerize's nested test), in AssCode's sandbox with private_net:
#   APP=/path/to/mesmerize-updater [STATES="none ready"] [KEYS=1] [DETAILS=1] bash tests/desktop/run.sh OUT WIDTH HEIGHT SCALE
here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); export REPO=${here%/tests/desktop}; M=${REPO%/packaging/*}
export APP=$(readlink -f "$APP") PW=$2 PH=$3 SC=$4 STATES KEYS DETAILS ICON CARD; w=$(mktemp -d); cp "$here/${CLIENT:-client.sh}" $w/client.sh; chmod +x $w/client.sh; rm -rf "$1"
for _ in $(seq ${SECS:-45}); do echo "sleep 1"; done > $w/steps
[ -d /etc/fonts ] || export FONTCONFIG_FILE=$M/dist-local/tools/fonts/fonts.conf
OUT_W=$2 OUT_H=$3 COSMIC_BACKEND=x11 COSMIC_X11_SIZE=$2x$3 PAGE=- XRESIZE=$M/dist-local/tools/xresize EIKEYS=$M/dist-local/alttab32/eikeys-hold NESTED_TIMEOUT=${NT:-80} \
  bash $M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh /usr/lib/cosmic-hdr/cosmic-comp $w/client.sh $M/dist-local/tools/shot $M/dist-local/tray/eip $w/steps "$1" 2>&1 | tail -2
for f in "$1"/*.ppm; do [ -e "$f" ] && ffmpeg -nostdin -loglevel error -y -i "$f" "${f%.ppm}.png" && rm "$f"; done; cat "$1/result.txt"
