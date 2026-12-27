#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# mesmerize-safe-mode in a folder of its own: test-safe-mode.sh [PROGRAM]. Reaches no real session.
set -u
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT; bad=0
tool=$t/mesmerize-safe-mode; install -m755 "${1:-$(dirname "$0")/mesmerize-safe-mode}" "$tool"
h=$t/home; mkdir -p "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1" "$h/.config/cosmic/com.system76.CosmicPanel/v1" "$h/.config/browser" "$h/.config/dconf" "$h/.config/gtk-4.0" \
    "$h/.config/autostart" "$h/.config/systemd/user/graphical-session.target.wants" "$h/.local/state/cosmic-comp" "$h/.local/state/cosmic" "$h/.local/state/lesshst.d" "$t/run"
echo glass > "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1/accent"; echo mine > "$h/.config/cosmic/com.system76.CosmicPanel/v1/entries"
echo tabs > "$h/.config/browser/tabs"; echo db > "$h/.config/dconf/user"; echo css > "$h/.config/gtk-4.0/gtk.css"; echo rc > "$h/.config/apprc"; echo '[Desktop Entry]' > "$h/.config/autostart/my-tray.desktop"
echo out > "$h/.local/state/cosmic-comp/outputs.ron"; ln -s /dev/null "$h/.config/systemd/user/graphical-session.target.wants/widgets.service"
run() { env -i PATH=/usr/bin HOME="$h" XDG_RUNTIME_DIR="$t/run" MESMERIZE_STOCK_START="$t/desktop" MESMERIZE_SAFE_WAIT=0.1 "$tool" "$@" 2>> "$t/log"; }
ok() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: '$2', expected '$3'"; bad=1; fi; }
before=$(cd "$h" && find . -path ./.local/state/mesmerize -prune -o -type f -exec sha256sum {} + | sort)
cat > "$t/desktop" <<'D'
#!/bin/bash
c=$XDG_CONFIG_HOME
{ echo "safe $MESMERIZE_SAFE_MODE"; ls "$c"; cat "$c/browser/tabs"; cat "$c/dconf/user"; ls "$c/gtk-4.0" "$c/cosmic" "$XDG_STATE_HOME"; ls "$XDG_RUNTIME_DIR/systemd/user"; } > "$HOME/../seen" 2>&1
mkdir -p "$c/cosmic/x"; echo stock > "$c/cosmic/x/y"; echo changed > "$c/dconf/user"; echo new > "$c/newapprc"
echo rc2 > "$c/apprc.tmp"; mv "$c/apprc.tmp" "$c/apprc"; echo more >> "$c/browser/tabs"
exit 7
D
chmod +x "$t/desktop"
run run; ok "the desktop's own exit status" $? 7
grep -q '^safe 1$' "$t/seen"; ok "safe mode is marked" $? 0
grep -q '^tabs$' "$t/seen"; ok "other programs see their settings" $? 0
grep -qE '^(gtk.css|autostart|cosmic-comp)$' "$t/seen"; ok "nothing of the desktop's own look, layout or autostart" $? 1
grep -q '^widgets.service.d$' "$t/seen" && grep -q '^app-my\\x2dtray@autostart.service.d$' "$t/seen"; ok "what the user added is left out" $? 0
ok "changed by a program: kept" "$(cat "$h/.config/browser/tabs" "$h/.config/apprc" "$h/.config/newapprc" | tr '\n' ' ')" "tabs more rc2 new "
ok "the user's database: untouched" "$(cat "$h/.config/dconf/user")" db
[ ! -e "$h/.config/cosmic/x" ] && [ ! -e "$h/.local/state/mesmerize/safe-mode/session" ] && [ -z "$(ls "$t/run/systemd/user")" ]; ok "nothing left behind" $? 0
echo tabs > "$h/.config/browser/tabs"; echo rc > "$h/.config/apprc"; rm "$h/.config/newapprc"
ok "everything else as before" "$(cd "$h" && find . -path ./.local/state/mesmerize -prune -o -type f -exec sha256sum {} + | sort)" "$before"
run next on; run login; ok "asked for: safe mode" $? 10; run login; ok "once" $? 0
run login; run login; run login; ok "three logins without a desktop: safe mode" $? 11
run login; ok "and then the normal desktop again" $? 0
run reset look; run reset panel; run keep panel; ok "planned" "$(run status | tail -n 1)" "reset look"
[ -e "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1/accent" ]; ok "nothing happens before the next login" $? 0
run login; [ ! -e "$h/.config/cosmic/com.system76.CosmicTheme.Dark" ] && [ -e "$h/.config/cosmic/com.system76.CosmicPanel/v1/entries" ]; ok "the look is put back, the panel is not" $? 0
b=$(run backups | head -n 1); mkdir -p "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1"; echo stock > "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1/accent"
run restore "$b"; run login; ok "a backup comes back" "$(cat "$h/.config/cosmic/com.system76.CosmicTheme.Dark/v1/accent")" glass
ok "what it replaced is a backup too" "$(cat "$h/.local/state/mesmerize/settings-backups/$(run backups | head -n 1)/c/cosmic/com.system76.CosmicTheme.Dark/v1/accent")" stock
run reset displays; run login; [ ! -e "$h/.local/state/cosmic-comp/outputs.ron" ]; ok "displays: the layout as well" $? 0
run reset nonsense; ok "no such part" $? 2; run restore ../../x; ok "no way out of the folder" $? 2
[ $bad = 0 ] || cat "$t/log"
exit $bad
