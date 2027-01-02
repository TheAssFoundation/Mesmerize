# Mesmer Mode

The game gets the best cores, everybody else gets out of the way, and when it ends everything goes back.

Some processors have two kinds of cores. A Ryzen 9 9950X3D has eight with a big cache (96 MB), which games like, and eight
with a higher clock. Left alone, a game runs on all of them, and so does a compile in the background, which throws the game's
data out of the big cache. Mesmer Mode puts the game on the cores with the big cache and everybody else on the others.

    mesmer-mode COMMAND...    start a game by hand (as a launch option in Steam: mesmer-mode %command%)
    mesmer-mode status        what is running where, in plain words
    mesmer-mode put-back      give everybody all cores back, now

With the Mesmerize desktop nobody has to type anything: the compositor says which window is a game, which process it belongs to and
whether it is in front (`net.mesmerize.Games1` on the session bus). It is the same list of games that decides about the refresh rate.

## Is it worth it?

Clair Obscur: Expedition 33 under GE-Proton 11-12 on Wayland, a Ryzen 9 9950X3D and a Radeon RX 9070 XT. The same minute on the same
rooftop, three times each, in turns; 1280x720 with the simplest picture, so that the processor is what counts. "Build" is a Linux
kernel compiling with 32 jobs at the same time. Measured on 1 January 2027 with `bench/run.sh`.

| | average fps | 1 % low | files compiled in that minute |
|---|---|---|---|
| nothing | 235 (233, 233, 239) | 150 (142, 155, 155) | |
| GameMode | 239 (243, 234, 241) | 165 (169, 159, 167) | |
| **Mesmer Mode** | **240** (244, 236, 239) | **168** (175, 160, 169) | |
| nothing, with a build | 62 (59, 62, 64) | 26 (22, 27, 27) | 3610 |
| GameMode, with a build | 64 (59, 65, 67) | 27 (24, 28, 30) | 3664 |
| **Mesmer Mode, with a build** | **216** (217, 217, 215) | **95** (96, 95, 95) | 1994 |

With a build running the game is more than three times as fast, and the build gets a little over half as much done. With nothing else
running there is no real difference to GameMode: three runs scatter more than that. In a picture that keeps the graphics card
busy, which is how people play, the differences without a build get smaller still.

Why the limit is on groups and not on processes: this game asks for all cores itself, thread by thread. Pinned with `taskset`, or by
GameMode, 101 of its 110 threads walked away again. Out of a group nobody walks.

## How

- Every game gets a group of its own (a systemd scope in `mesmer-game.slice`) that may use the cores with the big cache. The whole
  family goes: the game, wineserver, every helper. Never the launcher above it, and never the desktop or the sound.
- While a game is in front, `app.slice` and `background.slice` may only use the other cores. Looking at something else gives them
  all cores back after five seconds; the game keeps its own. Back in the game the limit is there at once.
- The game moves first, and only when it has arrived is anybody limited. If it does not arrive, nobody is.
- Which cores have the big cache is read from `/sys` at the start, never written down here. With one kind of core (most processors, and
  the 7800X3D) nobody is moved; the game only goes first when there is not enough for everybody.
- A publisher's launcher is not the game: as long as only the launcher is there, nobody is limited.
- Loading gets faster too: the save of the game above is there after 4.7 s instead of 5.9 s (three times each, nothing else running; to
  the title screen it is 28.5 s either way). Moving the game at its very first process, or when its window comes, makes no difference.
- No root anywhere. The user's own systemd may do all this; `mesmerize-tuning` allows it to hand out cores (`Delegate=cpuset`).

## Going back

systemd says when the last process of a game has ended, however that came about; nobody looks every second. If Mesmer Mode itself dies,
systemd runs `mesmer-mode put-back`. What was set before is remembered and comes back, and a login starts clean in any case.
Measured with a real game and a real kernel build: after `kill -9` of the game everybody had all cores again within 430 ms, after
`kill -9` of Mesmer Mode within 40 ms.

## What it does not do

- **Programs of the system** keep all cores: virtual machines started by the system (libvirt), Docker, services of root. They are not the
  user's to limit. A build in a terminal, a browser, or a container of the user's own is.
- It does not touch the graphics card, and it does not change the priority of single programs.

## Settings

Settings > Games: one switch for Mesmer Mode (on from the start), and a row for every game that has been played, with everything that can
be chosen for that game: refresh rate, cores, upscaling and frame generation. Cores are

| Choice | The game gets | Everybody else, while it is in front |
|---|---|---|
| Automatic | the cores with the big cache | the other cores |
| Big cache cores | the same, said out loud | the other cores |
| Fast cores | the cores with the higher clock | the cores with the big cache |
| All cores | all | all; the game only goes first |

A choice counts at once, also in the middle of a game. With one kind of core there is only the switch. Off means off: no game is
moved, nobody is limited, and neither the screen nor full speed is held.

What was chosen is in `~/.config/mesmer-mode/settings.json`, the games that were played in `~/.local/state/mesmer-mode/games.json`.
The page talks to the service (`net.mesmerize.MesmerMode1`: `Status`, `Switch`, `Choose`); nobody has to open those files.

## In GameMode's place

Programs that ask for GameMode by themselves go on working: Mesmer Mode answers on `com.feralinteractive.GameMode`, and the client library
in this package is GameMode's own, unchanged (1.8.2, BSD-3-Clause), for 64 bits and in `lib32-mesmer-mode` for 32. `gamemoderun` in an
old launch option does what `mesmer-mode` does. While GameMode itself is installed and running, it keeps its name on the bus and both work
side by side. What GameMode does for a game, one by one:

| GameMode | Here | Why |
|---|---|---|
| CPU governor on "performance", with a helper that runs as root | **Kept, without root.** While a game is in front, the program in charge of power (tuned or power-profiles-daemon) is asked to hold "performance" | It is made for that, puts back what was there, and lets go by itself when Mesmer Mode dies. On a computer that always runs on "performance" nothing changes |
| Platform profile on "performance", as root | The same request | tuned and power-profiles-daemon set it too |
| No screen saver | **Kept.** The desktop is asked to keep the screen on while a game is in front | Somebody who plays with a controller touches neither mouse nor keyboard |
| Split-lock punishment off during a game, as root | **Off always**, one line in `mesmerize-tuning` | The kernel slows programs down that lock memory in an odd way, to protect the users of a shared server from each other. Some Windows games do. Nobody shares this computer, and so no helper with root is needed |
| Pin the game's threads, or park cores | **Replaced**, this is what Mesmer Mode is for | See above: 101 of 110 threads walked away |
| Cache or clock first (`amd_x3d_mode`), as root | Left out | It tells the kernel which cores to fill first. Who is told exactly where to run does not need the hint |
| Disk priority (ioprio) | Left out | It needs a disk scheduler that knows priorities. SSDs run without one |
| Nice value, real-time scheduling | Left out | Off in GameMode too unless asked for. The game's group comes first already when there is not enough |
| Graphics card clocks | Left out | Off in GameMode too ("here be dragons"); CoreCtrl, LACT or zensmu do it |
| Scripts at start and end, lists of who may ask | Left out | Nothing in Mesmerize used them. `gamemode.ini` is not read |

## Tests

| What | Where |
|---|---|
| Which cores are which (9950X3D, 7950X3D, 9950X, 7800X3D, Intel with two kinds, missing files), every order of events, whose process belongs to which game | `cargo test`, made-up `/sys` and `/proc` |
| One game, two games, `kill -9` of the game, of Mesmer Mode, of both at once, logging out during a game, a limit the user had set before, a systemd that may not hand out cores, no service at all; every call of GameMode, with a 64-bit and a 32-bit program, screen and power held and let go | `tests/vm/run.sh`: a throwaway computer with a login of its own |
| Windows in front, in the back, closed; two games, a launcher, browser and video player and the Unreal editor (no games) | `tests/windows.sh`, in a compositor of its own |
| A real game found by the compositor, on Wayland and on XWayland, looked away from, killed | `tests/signal.sh`, in a compositor of its own |
| The Games page: 1080p at 100 and 200 %, 4K at 100, 140 and 200 %, one kind of core, no games yet, Mesmer Mode not installed; what a click saves | `tests/settings/run.sh`, in a desktop of its own, with a stand-in for the service |
| A real Proton game on Wayland and on XWayland, a real kernel build, where every thread runs, `kill -9` of both | `tests/real.sh`, on the processor itself |
| The numbers above | `bench/run.sh`, `bench/loading.sh` |

GPL-3.0-only. Written with AI assistance (Claude). The idea of a mode for games, and the launch option, come from
[GameMode](https://github.com/FeralInteractive/gamemode) by Feral Interactive (BSD-3-Clause).
