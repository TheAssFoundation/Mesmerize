#!/bin/bash
# Runs as root inside the throwaway computer (8 cores; the made-up /sys gives cores 0-3 the big cache). See run.sh.
cd /work; exec > /work/result.txt 2>&1
ok=0; bad=0
check() { if [ "$2" = "$3" ]; then ok=$((ok+1)); echo "ok    $1: $2"; else bad=$((bad+1)); echo "WRONG $1: $2, expected $3"; fi; }
pacman -U --noconfirm --noprogressbar /work/*.pkg.tar.zst > /tmp/install.log 2>&1 || { cat /tmp/install.log; echo "WRONG the packages"; bad=1; }
install -Dm644 delegate.conf -t /etc/systemd/system/user@.service.d/
mkdir -p /etc/systemd/user/mesmer-mode.service.d
printf '[Service]\nExecStart=\nExecStart=/usr/bin/mesmer-mode service --sys /work/sys\n' > /etc/systemd/user/mesmer-mode.service.d/test.conf
systemctl daemon-reload; loginctl enable-linger kim; U=$(id -u kim); R=/run/user/$U; G=/sys/fs/cgroup/user.slice/user-$U.slice/user@$U.service
as() { runuser -u kim -- env XDG_RUNTIME_DIR=$R DBUS_SESSION_BUS_ADDRESS=unix:path=$R/bus "$@"; }
up() { for _ in $(seq 100); do [ -S $R/bus ] && as systemctl --user is-system-running 2>/dev/null | grep -qE "running|degraded" && return; sleep .1; done; echo "WRONG no user session"; }
cores() { local g=$G/$1; while [ ! -f "$g/cpuset.cpus.effective" ] && [ "$g" != / ]; do g=$(dirname "$g"); done; cat "$g/cpuset.cpus.effective"; }
# a compile in a terminal: 16 busy programs in a scope of app.slice
compile() { as systemd-run --user -q --unit=terminal --slice=app.slice bash -c 'for i in $(seq 16); do (while :; do :; done) & done; wait'; sleep .3; }
# a launcher in app.slice that starts a game with Mesmer Mode, as Steam does
game() { rm -f /tmp/$1.seen; as systemd-run --user -q --collect --unit=steam-$1 --slice=app.slice -p KillMode=process mesmer-mode /work/fake-game /tmp/$1.seen "$2"; for _ in $(seq 200); do [ -s /tmp/$1.seen ] && break; sleep .01; done; }
scope() { ls "$G/mesmer.slice/mesmer-game.slice" 2>/dev/null | grep -c '\.scope$'; }
pids() { cat "$G"/mesmer.slice/mesmer-game.slice/*.scope/cgroup.procs; }
# how long until the compile may use all cores again, in milliseconds; at most 5 s
back() { local t=$(date +%s%N); while [ "$(cores app.slice)" != 0-7 ]; do [ $(($(date +%s%N) - t)) -gt 5000000000 ] && { echo never; return; }; sleep .002; done; echo $((($(date +%s%N) - t) / 1000000)); }
fast() { [ "$1" != never ] && [ "$1" -lt 1000 ] && echo "under a second" || echo "$1"; }
# on which cores the compilers are right now, looked at 40 times. Only who is running: the shell that waits for them sleeps, and the
# kernel goes on naming the core it was on last
ran() { for _ in $(seq 40); do for p in $(cat "$G/app.slice/terminal.service/cgroup.procs"); do awk '{print $39 > ($3 == "R" ? "/dev/stdout" : "/tmp/asleep")}' /proc/$p/stat; done; sleep .02; done 2>/dev/null | sort -nu | tr '\n' ' '; }
up; as systemctl --user daemon-reload

echo; echo "== one game beside a compile"
compile; check "compile before" "$(cores app.slice)" 0-7
game a 60; sleep 1
check "the game's cores" "$(cores "mesmer.slice/mesmer-game.slice/$(ls $G/mesmer.slice/mesmer-game.slice | grep scope)")" 0-3
check "everybody else" "$(cores app.slice)" 4-7
check "where the compilers ran" "$(ran)" "4 5 6 7 "; echo "      asleep, last seen on: $(sort -nu /tmp/asleep | tr '\n' ' ')"
check "where the game ran" "$(cat /tmp/a.seen)" "xxxx...."
check "its helper moved along" "$(pids | wc -l)" 2
check "sound is not limited" "$(cores session.slice)" 0-7
as mesmer-mode status
echo; echo "== kill -9 the game"
kill -9 $(pids); ms=$(back); echo "      $ms ms"; check "cores are back" "$(fast $ms)" "under a second"
sleep .5; check "where the compilers ran" "$(ran)" "0 1 2 3 4 5 6 7 "; check "groups left" "$(scope)" 0

echo; echo "== kill -9 Mesmer Mode during a game"
game a 60; sleep .3; check "limited" "$(cores app.slice)" 4-7
kill -9 "$(as systemctl --user show mesmer-mode -p MainPID --value)"; ms=$(back); echo "      $ms ms"; check "cores are back" "$(fast $ms)" "under a second"
sleep 2; check "it runs again" "$(as systemctl --user is-active mesmer-mode)" active; check "the game plays on" "$(pids | wc -l)" 2
check "and nobody is limited" "$(cores app.slice)" 0-7
echo; echo "== and both at once"
kill -9 $(pids); sleep .3; game a 60; sleep .3; check "limited" "$(cores app.slice)" 4-7
kill -9 $(pids) "$(as systemctl --user show mesmer-mode -p MainPID --value)"; ms=$(back); echo "      $ms ms"; check "cores are back" "$(fast $ms)" "under a second"
sleep 2; check "nothing left over" "$(ls $R/mesmer-mode | wc -l) $(scope)" "0 0"

echo; echo "== two games"
game a 60; game b 60; sleep .3; check "groups" "$(scope)" 2; check "limited" "$(cores app.slice)" 4-7
kill -9 $(cat $G/mesmer.slice/mesmer-game.slice/*-"$(pgrep -o fake-game)".scope/cgroup.procs); sleep 1
check "one is left" "$(scope)" 1; check "still limited" "$(cores app.slice)" 4-7
kill -9 $(pids); ms=$(back); check "after the last one" "$(fast $ms)" "under a second"

echo; echo "== a game that ends by itself"
t=$(date +%s); as systemd-run --user -q --wait --pipe --slice=app.slice mesmer-mode /work/fake-game /tmp/c.seen 1; check "its own exit status" $? 7
sleep .3; check "cores are back" "$(cores app.slice)" 0-7
echo; echo "== stopped the normal way, and a limit the user had set before"
as systemctl --user set-property --runtime app.slice AllowedCPUs=1-6; game a 60; sleep .3; check "limited" "$(cores app.slice)" 4-7
as systemctl --user stop mesmer-mode; sleep .3; check "the user's own limit is back" "$(cores app.slice)" 1-6
kill -9 $(pids); as systemctl --user set-property --runtime app.slice AllowedCPUs=

echo; echo "== logged out during a game"
game a 60; sleep .3; check "limited" "$(cores app.slice)" 4-7; loginctl disable-linger kim; loginctl terminate-user kim; systemctl stop user@$U; sleep 1
check "nothing of it runs" "$(pgrep -c fake-game)" 0; loginctl enable-linger kim; systemctl start user@$U; up; compile
check "the next login is clean" "$(cores app.slice)" 0-7
game a 30; sleep .3; check "and works" "$(cores app.slice)" 4-7; kill -9 $(pids); sleep .5

echo; echo "== where GameMode was"
gm() { as busctl --user call com.feralinteractive.GameMode /com/feralinteractive/GameMode com.feralinteractive.GameMode "$@"; }
count() { as busctl --user get-property com.feralinteractive.GameMode /com/feralinteractive/GameMode com.feralinteractive.GameMode ClientCount; }
as systemctl --user stop mesmer-mode 2>/dev/null; check "nobody plays, and the question starts us" "$(gm QueryStatus i 1)" "i 0"; check "count" "$(count)" "i 0"
as /work/pretend /tmp/screen &
echo '<busconfig><policy context="default"><allow own="org.freedesktop.UPower.PowerProfiles"/><allow send_destination="org.freedesktop.UPower.PowerProfiles"/></policy></busconfig>' | install -Dm644 /dev/stdin /etc/dbus-1/system.d/pretend.conf
busctl call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig; /work/pretend /tmp/speed speed & sleep .5
for bits in 64 32; do
  as systemd-run --user -q --collect --unit=feral$bits --slice=app.slice -p StandardOutput=truncate:/tmp/feral$bits /work/client$bits 2; sleep 1
  check "$bits bit: limited" "$(cores app.slice)" 4-7; check "count" "$(count)" "i 1"; check "the screen stays on, at full speed" "$(cat /tmp/screen /tmp/speed)" xx
  p=$(pgrep -x client$bits); check "listed" "$(gm ListGames)" "a(io) 1 $p \"/com/feralinteractive/GameMode/Games/$p\""
  check "what it is" "$(as busctl --user get-property com.feralinteractive.GameMode /com/feralinteractive/GameMode/Games/$p com.feralinteractive.GameMode.Game Executable)" "s \"/work/client$bits\""
  sleep 2; check "its answers" "$(cat /tmp/feral$bits)" "start 0 status 2 end 0 status 0"; check "cores are back" "$(cores app.slice)" 0-7; check "neither any more" "$(cat /tmp/screen /tmp/speed)" ""
done
as systemd-run --user -q --collect --unit=other --slice=app.slice sleep 30; p=$(systemctl --user -M kim@ show other -p MainPID --value 2>/dev/null || as systemctl --user show other -p MainPID --value)
check "by number" "$(gm RegisterGameByPID ii 1 $p) $(gm QueryStatusByPID ii 1 $p) $(cores app.slice) $(gm UnregisterGameByPID ii 1 $p)" "i 0 i 2 4-7 i 0"; sleep 5.5; check "cores are back" "$(cores app.slice)" 0-7
check "by pidfd" "$(as /work/pretend pidfd RegisterGameByPIDFd $p) $(as /work/pretend pidfd QueryStatusByPIDFd $p) $(cores app.slice)" "0 2 4-7"
kill -9 $p; ms=$(back); check "killed: cores are back" "$(fast $ms)" "under a second"; sleep .2; check "count" "$(count)" "i 0"
check "a process that is not there" "$(gm RegisterGame i 999999) $(gm UnregisterGame i 999999) $(gm RefreshConfig)" "i -1 i -1 i 0"
as systemd-run --user -q --collect --unit=old --slice=app.slice gamemoderun /work/fake-game /tmp/old.seen 30; sleep 1; check "gamemoderun" "$(cores app.slice) $(pids | wc -l)" "4-7 2"
kill -9 "$(as systemctl --user show mesmer-mode -p MainPID --value)"; sleep .5; check "killed: both promises end too" "$(cat /tmp/screen /tmp/speed)" ""; kill -9 $(pids); sleep 2

# again and again, when asked for: right after a login everything starts at once
for i in $(seq "$(cat logins 2>/dev/null || echo 0)"); do
  loginctl disable-linger kim; loginctl terminate-user kim; systemctl stop user@$U; sleep .5; loginctl enable-linger kim; systemctl start user@$U; up; compile
  t=$(date +%s%N); game a 30; ms=$((($(date +%s%N) - t) / 1000000)); [ $ms -gt 500 ] && { echo "login $i: slow, $ms ms"; journalctl -b --no-pager -o short-precise --since "-6s" > slow.$i; }; echo "login $i: $ms ms"; sleep .2; kill -9 $(pids); sleep .3
done

echo; echo "== one kind of core: nobody moves, the game goes first"
printf '[Service]\nExecStart=\nExecStart=/usr/bin/mesmer-mode service --sys /work/same\n' > /etc/systemd/user/mesmer-mode.service.d/test.conf
as systemctl --user stop mesmer-mode; as systemctl --user daemon-reload
used() { awk '/^usage_usec/{print $2}' "$G/$1/cpu.stat"; }
game a 20; sleep .5; check "everybody else" "$(cores app.slice)" 0-7
g0=$(used mesmer.slice); o0=$(used app.slice); sleep 4; g=$(($(used mesmer.slice) - g0)); o=$(($(used app.slice) - o0)); share=$((100 * g / (g + o)))
echo "      the game gets $share % of the processor, the compile $((100 - share)) %"; check "the game goes first" "$([ $share -ge 80 ] && echo yes)" yes
as mesmer-mode status; kill -9 $(pids); sleep .5

echo; echo "== systemd may not hand out cores: nobody is limited, the game starts"
printf '[Service]\nExecStart=\nExecStart=/usr/bin/mesmer-mode service --sys /work/sys\n' > /etc/systemd/user/mesmer-mode.service.d/test.conf
mkdir -p /etc/systemd/system/user@.service.d; printf '[Service]\nDelegate=\nDelegate=cpu memory pids\n' > /etc/systemd/system/user@.service.d/zz.conf
systemctl daemon-reload; systemctl restart user@$U; up; as systemd-run --user -q --wait --pipe --slice=app.slice mesmer-mode /work/fake-game /tmp/c.seen 1; check "exit status" $? 7
check "no limit" "$(cat $G/app.slice/cpuset.cpus.effective 2>/dev/null || echo none)" none
echo; echo "== no service at all"
rm /usr/share/dbus-1/services/{net.mesmerize.MesmerMode1,com.feralinteractive.GameMode}.service; as systemctl --user mask --now mesmer-mode 2>/dev/null; as busctl --user call org.freedesktop.DBus / org.freedesktop.DBus ReloadConfig
as mesmer-mode /work/fake-game /tmp/c.seen 1; check "the game starts anyway" $? 7
echo; echo "$ok right, $bad wrong"; journalctl -b --no-pager -o short-precise _SYSTEMD_USER_UNIT=mesmer-mode.service > /work/service.log; sync
