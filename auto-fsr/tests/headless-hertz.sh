#!/bin/bash
# host.sh SOCKETFILE: dist-local/tools/headless/run.sh with a screen of OUT_W x OUT_H at HERTZ (its own is 60 Hz)
H=$(cd "$(dirname "$(readlink -f "$0")")/../../dist-local/tools/headless" && pwd); unset WAYLAND_DISPLAY DISPLAY
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDER_DRM_DEVICE=${WLR_RENDER_DRM_DEVICE:-/dev/dri/renderD128} LD_LIBRARY_PATH=$H/root/usr/lib SOCKETFILE=$(readlink -f "$1") RANDR=$H/pkg/wlr-randr/x/usr/bin/wlr-randr
exec "$H/root/usr/bin/cage" -- /usr/bin/env -u LD_LIBRARY_PATH bash -c 'echo $$ > "$SOCKETFILE.pid"; "$RANDR" --output HEADLESS-1 --custom-mode "${OUT_W}x${OUT_H}@${HERTZ:-60}Hz"; "$RANDR"; echo "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" > "$SOCKETFILE"; exec sleep infinity'
