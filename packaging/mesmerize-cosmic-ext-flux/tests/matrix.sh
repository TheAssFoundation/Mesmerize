#!/bin/bash
# matrix.sh DAEMON VIDEO1 VIDEO2 OUT [FADE_MS]: a change of video on an invisible desktop at 1080p and 4K, each at 100 % and 200 %, and at
# 4K 140 % (the maintainer's, an odd 2743 pixels inside). Needs sockets (AssCode: private_net) and videos in a readable place.
# QUIET=1: no pictures, for the numbers. SIZES="1920x1080@1 ..." for others. Look at OUT/sheet.jpg: one row per size, pictures taken during the fade.
M=$(cd "$(dirname "$(readlink -f "$0")")/../../.." && pwd); T=$M/packaging/mesmerize-cosmic-ext-flux/tests
D=$(readlink -f "$1") A=$(readlink -f "$2") B=$(readlink -f "$3"); mkdir -p "$4"; O=$(readlink -f "$4"); L=${5:-2000}; mkdir -p -m1777 /tmp/.X11-unix
for s in ${SIZES:-1920x1080@1 1920x1080@2 3840x2160@1 3840x2160@2 3840x2160@1.4}; do
  export W=${s%x*} H=${s#*x} S=${s#*@}; H=${H%@*}; o=$O/$s; rm -rf "$o"; mkdir -p "$o"; echo "== $s"
  WAIT=${WAIT_:-16} SDIR=${SDIR:-/dev/shm} timeout 90 bash "$M/dist-local/app-theme/bench.sh" "$o" "p=env SPAN=${SPAN:-false} ${ENV:-} QUIET=${QUIET:-} SHOT=$M/dist-local/tools/shot FILM=${FILM:-} OUT=$o bash $T/change.sh $D $A $B $S $L" >/dev/null
  cat "$o/p.log"; python3 -I "$T/wire.py" "$o/daemon.log"; grep -aE 'panick|rotocol error| ERROR ' "$o/daemon.log" "$o/.comp.log" | head -3
done
[ -n "${QUIET:-}" ] || python3 -I - "$O" <<'P'
import glob, sys
from PIL import Image
rows = sorted(glob.glob(sys.argv[1] + "/*@*/")); sheet = Image.new("RGB", (6 * 480, len(rows) * 270))
for r, d in enumerate(rows):
    for c, f in enumerate([f"fade{i}.ppm" for i in range(1, 6)] + ["end.ppm"]):
        try: sheet.paste(Image.open(d + f).convert("RGB").resize((480, 270)), (c * 480, r * 270))
        except OSError as e: print(e)
sheet.save(sys.argv[1] + "/sheet.jpg", quality=88); print("rows:", *[d.split("/")[-2] for d in rows])
P
