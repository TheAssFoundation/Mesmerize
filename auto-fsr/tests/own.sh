# The user's own Unreal work is left alone, a bought Unreal game is not: the same game under different paths.
G=${CL%/*}/sdl-game; CP=$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt"); X=$(tr '\0' ' ' < /proc/$(pgrep -P $CP -x Xwayland | head -1)/cmdline | grep -o ' :[0-9]*' | tr -d ' ')
set_ games true
try() { p="$S/$1"; mkdir -p "${p%/*}"; cp "$G" "$p"; for d in wayland x11; do DISPLAY=$X SDL_VIDEO_DRIVER=$d "$p" 1920 1080 4 > /dev/null & sleep 3; echo "$1 ($d): upscalers $(upscalers)"; status; wait $!; done; }
try "UE/Engine/Binaries/Linux/UnrealEditor"
try "Unreal Projects/Mine/Binaries/Linux/Mine-Linux-Shipping"
try "Steam/steamapps/common/Bought/Bought/Binaries/Linux/Bought"
set_ apps '{"mine-linux-shipping": true}'; echo "with Always:"; try "Unreal Projects/Mine/Binaries/Linux/Mine-Linux-Shipping"
