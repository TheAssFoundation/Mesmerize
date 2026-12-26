#!/bin/sh
# mesmerize-game-env: what it prints for each state of the switch.
set -eu
env_=$(dirname "$(readlink -f "$0")")/mesmerize-game-env; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
k=$t/cosmic/net.mesmerize.AutoFsr/v1; mkdir -p "$k"
is() { [ "$2" = "$3" ] || { echo "FAILED $1: '$2' instead of '$3'"; exit 1; }; echo "ok $1"; }
run() { env -u PROTON_ENABLE_WAYLAND -u MESMERIZE_GAME_WAYLAND XDG_CONFIG_HOME="$t" "$@" "$env_"; }
on="PROTON_ENABLE_WAYLAND=1
MESMERIZE_GAME_WAYLAND=1"
is "never set" "$(run)" ""
printf true > "$k/games"; is "on, no newline in the file" "$(run)" "$on"
echo true > "$k/games"; is "on" "$(run)" "$on"
is "the user's own 0 stays" "$(run PROTON_ENABLE_WAYLAND=0)" ""
echo false > "$k/games"; is "off" "$(run)" ""
is "our own value from login is asked again" "$(run PROTON_ENABLE_WAYLAND=1 MESMERIZE_GAME_WAYLAND=1)" ""
