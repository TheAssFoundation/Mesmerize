#!/bin/bash
# build-load.sh start|stop|count : a kernel build on all threads, the way a terminal would start it (a scope of its own in
# app.slice), in RAM. `count` says how many files it has compiled so far.
WORK=${WORK:-/mnt/3cf44198-70dd-40b7-9bf2-47ee244f4c4f/AgentScratch/mesmer-mode}; SRC=$WORK/src/linux-6.18
O=/dev/shm/mesmer-mode-build; U=mesmer-bench-build
case $1 in
  start)
    rm -rf "$O"; mkdir -p "$O"; [ "$(findmnt -T "$O" -n -o FSTYPE)" = tmpfs ] || exit 1
    make -s -C "$SRC" O="$O" allmodconfig > "$O.log" 2>&1 || exit 1
    # without what needs other tools or is one slow step at the start
    "$SRC/scripts/config" --file "$O/.config" -d DEBUG_INFO -e DEBUG_INFO_NONE -d DEBUG_INFO_DWARF_TOOLCHAIN_DEFAULT -d DEBUG_INFO_BTF -d WERROR -d GCC_PLUGINS -d RUST -d MODULE_SIG -d SYSTEM_TRUSTED_KEYRING
    make -s -C "$SRC" O="$O" olddefconfig >> "$O.log" 2>&1
    systemd-run --user --scope -q --unit=$U -p MemoryMax=20G make -k -C "$SRC" O="$O" -j"$(getconf _NPROCESSORS_CONF)" >> "$O.log" 2>&1 &
    # as many jobs as the processor has threads, also when this group may use only some of them: a build that was there before the game
    # the first files are made one after the other; wait until compilers fill the machine
    for _ in $(seq 120); do [ "$(pgrep -c -x cc1)" -ge 20 ] && break; sleep 1; done
    pgrep -c -x cc1 ;;
  count) grep -c '^  CC' "$O.log" ;;
  stop) systemctl --user stop $U.scope 2>/dev/null; rm -rf "$O" "$O.log"; true ;;
esac
