# Process ownership and recovery: what exists, what was built

Companion to the [Process Recovery Policy](process-recovery.md). Part 1 is the audit the policy asks for
before implementation. Part 2 is what has been built against it and how far it is tested.

## 1. Audit (2026-12-23)

Read from the sources at the `epoch-1.12.0` pins, from `launch-pad` at the commit `cosmic-session` locks
(`3349902d`), and from the owner's running session (COSMIC 1.12.0 packages, `mesmerize-cosmic-hdr` mz7
compositor). Nothing in this part was changed or stopped to obtain it.

### Who starts and restarts what

```
display manager
└─ start-cosmic / start-mesmerize (shell)              no supervision; resets failed units, exports environment
   └─ cosmic-session                                   supervisor of the session; restarted by nobody
      ├─ cosmic-comp            via launch-pad         exit 0 → session ends; anything else → whole session restarts
      ├─ cosmic-settings-daemon via launch-pad  ┐
      ├─ cosmic-notifications   via launch-pad  │      one launch-pad ProcessManager, one global restart rule
      ├─ cosmic-panel           via launch-pad  │      (see below); each child also gets a systemd scope
      │   └─ applets (cosmic-applet-*, …)       │      children of cosmic-panel: the panel's own business
      ├─ cosmic-app-library, cosmic-launcher,   │
      │  cosmic-workspaces, cosmic-osd,         │
      │  cosmic-osk, cosmic-bg, cosmic-greeter, │
      │  cosmic-files-applet, cosmic-idle       ┘
      └─ orca (screen reader)   via launch-pad         started and stopped by the accessibility setting
   systemd --user                                      supervisor of everything below
      ├─ cosmic-session.target (BindsTo graphical-session.target), started and stopped by cosmic-session
      ├─ xdg-desktop-portal-cosmic, CosmicStatusNotifierWatcher   D-Bus activated, Restart=no
      ├─ cosmic-ext-flux-daemon          Restart=on-failure, 3 s, 5 starts / 10 s
      ├─ kron-shuffle, ass-reconnect     Restart=on-failure, 10 s, 5 starts / 10 s, PartOf graphical-session
      ├─ mesmerize-widgets               only where cosmic-session does not have it (below): Restart=always, 2 s, 10 starts / 120 s
      ├─ mesmer-meter                    Restart=always, 10 s     (not part of this work; never touched)
      ├─ pipewire, wireplumber, portals  their packages' settings
      └─ XDG autostart entries as app-*@autostart.service         no restart
```

Every managed process has exactly one supervisor today; nothing is supervised twice. `cosmic-comp.service`
exists in the compositor's source with `Restart=never` but is not what starts the compositor in this
session (cosmic-session does).

### What launch-pad does (commit 3349902d, read in full)

- Restarts a child **only when its exit is not a success**. A child that leaves with status 0 is never
  started again, whoever asked or did not ask for the exit.
- Passes the exit code to its caller but **not the signal**: a crash, an OOM kill and an outside SIGTERM
  all look the same.
- Backoff: `2^restarts × random(0..base)`, capped at 60 s; the restart count is reset after 60 s of
  uptime. cosmic-session sets base 10 ms and unlimited restarts. So a child that always fails is started
  about 14 times in the first minutes and then once a minute, forever. The random factor can be 0, which
  makes a restart immediate.
- No per-process budget, no quarantine, no readiness or health notion, no hang detection.
- One setting for all children of a ProcessManager.

### What cosmic-session does around it

- **Compositor:** on any compositor exit it stops every child and asks for a session restart (or exit, on
  status 0). Because unlimited restarts are set, launch-pad *also* restarts the compositor itself before
  the session restart kills it again: the owner's journal shows `restarted process … cosmic-comp, now at 1
  restarts` followed by `cosmic-comp exited with error code 137` on each compositor crash.
- **Panel and notifications** share a socket pair: when one is restarted the other is stopped and started
  with a new pair.
- **Session end:** only the settings daemon is stopped on purpose; the rest die when cosmic-session
  drops them.
- **Reporting:** the journal only. The user is told nothing.
- **Intent:** not modelled. "Wanted running" exists only as "was started once".

### Dependencies

| Service | Needs | How that is expressed today |
|---|---|---|
| every session component | the compositor (Wayland socket, environment sent over the session socket) | start order in cosmic-session |
| cosmic-panel ↔ cosmic-notifications | each other's end of a socket pair | restart-together code in cosmic-session |
| components reading settings | cosmic-settings-daemon | start order only; not waited for |
| screen reader | the accessibility setting | a11y watcher in cosmic-session |
| kron-shuffle | cosmic-ext-flux-daemon (D-Bus) | not expressed in the unit |
| user services with `PartOf=graphical-session.target` | the session | systemd |

Dependencies between components beyond these were not established and are not declared.

### Gaps against the policy

| Policy | Before this work |
|---|---|
| Desired state kept apart from observed state | Not modelled. |
| Exit 0 or SIGTERM is not intent by itself | Exit 0 ends supervision of that child for good. |
| Budget, capped backoff, quarantine | Backoff capped; no budget, no quarantine: retries forever. |
| Failure classes from evidence | None; signal not even visible. |
| Ready / healthy / degraded / unverified | None. |
| Ledger, notifications, Settings view | None. |
| One supervisor per service | Holds. |

## 2. Recovery: what is built

Branch `mesmerize/recovery` of `cosmic-session` (packaged as `mesmerize-cosmic-session`, see
`packaging/`). **cosmic-session stays the one supervisor of the session components**; no new supervisor
process exists. launch-pad keeps the compositor only, now without its own restart (so a compositor crash
starts exactly one new compositor). The components are spawned by the recovery module itself, because
launch-pad cannot restart a clean exit and does not report signals.

| Piece | Where |
|---|---|
| Decisions as a state machine without I/O or clock | `src/recovery/engine.rs` |
| Declared services with readiness and health criteria | `src/recovery/services.rs` |
| Spawning, stopping, probes, notifications | `src/recovery/runtime.rs` |
| Ledger (atomic, bounded) | `src/recovery/ledger.rs` |
| Bus interface `net.mesmerize.Recovery1` (`Ledger`, `Status`, `Retry`, `Stop`, `Start`, `SetProtection`) | `src/service.rs` |
| Settings page (System & accounts, Process protection): the switch and a short status | cosmic-settings `src/pages/system/protection.rs` (patch 0004 in `packaging/mesmerize-cosmic-hdr/cosmic-settings/`) |
| Deterministic fault injection on the engine | `src/recovery/tests.rs` |
| Fault injection on the real binary, isolated | `tests/recovery_session.rs`, `tests/support/` |

### Behaviour

- **Intent.** Each service has a desired state. Only three things count as intent: a `Stop`/`Start`
  request (bus interface, accessibility setting), the end or restart of the session, and the supervisor's
  own peer restart. Any other exit, status 0 and SIGTERM included, is a failure and is recovered.
  Stop and session end override backoff, quarantine and a spawn that is already in flight.
  One exception must be declared per service: a service may state that leaving with status 0 ends its work
  (phase `finished`: no failure, no restart, started again with the next session). Declared only for
  `cosmic-greeter`, whose lock screen exits 0 after the unlock when there is no logind.
- **Budget and backoff.** 5 failures per episode; delays 0.1 s doubling to a 30 s cap, no random part.
  The budget is reset after 60 s of passing health probes, or after 5 min of being ready for services that
  have no probe.
- **Quarantine.** After the budget: the service stays enabled, restarts pause, one notification. It is
  tried again after 5 min (doubling to 1 h), on `Retry`, when its executable changes on disk, or when a
  declared dependency comes back. A failed trial goes straight back to quarantine, silently.
- **Classes** (ledger field `class`), each tied to what was observed:
  `binary_failure` (could not be executed; exit 126/127), `memory_pressure` (systemd reports the service's
  scope as OOM-killed), `dependency_unavailable` (a declared dependency or the compositor was down),
  `configuration_failure` (an exit status the service declares for it; 78 by default), `hang` (probe
  failed and the supervisor restarted it), `crash` (fault signal; cause of the fault not known),
  `external_termination` (termination signal the supervisor did not send), `unexpected_clean_exit`,
  `unknown` (non-zero status, nothing else).
- **States.** `started` → `ready` (declared criterion met) → health `healthy` / `degraded` /
  `unverified`. A service that is not ready in 15 s is marked degraded and left running. Recovery is
  logged and told to the user only once the probe passes; for services without a probe it is worded
  "ready; health cannot be checked further".
- **Probes.** Readiness: the service's own process owns its bus name. Health: a `Peer.Ping` round trip to
  that name every 15 s, 2 s limit, three misses in a row before "degraded". This shows that the service's
  bus dispatch is alive, nothing more. Checked by hand against the nine names in the owner's running
  session. cosmic-panel, cosmic-bg, cosmic-greeter, cosmic-files-applet and cosmic-idle declare only
  "has stayed up 3 s": the panel, background and greeter own no name, and `FileManager1` and
  `ScreenSaver` can be held by other software.
- **Hangs** are reported (degraded, one notification), not restarted: `restart_on_hang` exists and is
  tested, but is off for every real component until it has been qualified on a real session.
- **Compositor loss.** Components that die because the compositor died are booked as
  `dependency_unavailable`, spend no budget and are not started into a dead compositor. The session
  restart then brings everything back, without the two seconds upstream waited at every session end (the
  supervisor waits for each process instead). Repeated compositor crashes back off (same delays, capped;
  cleared after a session that lasted a minute); the compositor is never quarantined, because without it
  there is no desktop to report to. Open applications are lost exactly as before: **nothing here makes
  applications survive a compositor crash.**
- **State.** The supervisor never touches a service's configuration or state. Its own ledger is written
  to a temporary file, synced and renamed; an unreadable ledger is kept as `ledger.json.unreadable`.
- **Ledger.** `~/.local/state/mesmerize/recovery/ledger.json`: per service the desired state, phase,
  health, criteria, pid, executable with size and change time, owning package (from `pacman -Qo`, asked
  after a failure), failures against the budget, next attempt, last class and recovery time; plus the last
  100 failure records with exit status or signal, attempt, uptime, the last 20 stderr lines, whether the
  executable was replaced while running, a core dump path if systemd-coredump has one, and the recovery
  time. The same content is served by `Ledger()` on the bus.
- **Notifications** (through the running notification service only; never starts one): quarantine,
  an outage longer than 20 s, a service that stops answering, and "working again" after any of those.
  One per episode.

### Test status

Isolated, on stand-ins (`cargo test --no-default-features --features fault-injection`; 29 engine tests,
17 scenarios on the real binary with a private bus, a stand-in compositor and stand-in components):
single crash, clean unexpected exit, outside SIGTERM, hang, crash loop into quarantine, automatic and
explicit retry, package update ending quarantine, missing executable, panel/notifications restart with new
sockets, concurrent failures, user stop against recovery (including the same-moment race), session end
with a process that ignores SIGTERM, compositor crash, compositor crash loop, unreadable ledger and
history across sessions. The package build runs the whole suite in `check()`.
Memory pressure is tested two ways: the class in the engine tests, and the systemd evidence against the
real user manager (`-- --ignored oom`).

Compared with an unmodified upstream build under the same conditions (`tests/support/control.py`, one run
each, default timings): upstream never restarts a component that exits with status 0 and starts an
always-failing one 14 times in 90 s without end; the Mesmerize build restarts the first and quarantines
the second after 6 starts. A single killed component is back after 204 ms instead of 5 ms (the exit is
held 100 ms to be judged, then the first backoff), and components are back 117 ms after a compositor
crash instead of 2011 ms.

Nested, with the real components (`dist-local/recovery/nested-real.py`: a build without systemd and
logind support, the stock compositor as a window, private buses, no logind; one run after the fix): all 12
components ready in 3.7 s; killed components back in 0.3 s (3.2 s for those whose only criterion is "has
stayed up 3 s"); panel and notifications restarted together; a stopped launcher reported and cleared;
Stop/Start honoured; compositor crash recovered in 4.0 s with no failure booked; session end in 0.16 s with
nothing left. The first nested run is what exposed the lock-screen fault described above.
Open from that run: cosmic-osd does not answer `Peer.Ping` there (it does on the live session), so it is
shown as degraded.

First real login (2026-12-23, HDR session, package mz2): all 12 components ready, no failure, no restart, a
scope per component. One wrong "cosmic-osd is not responding" notice: cosmic-osd holds
`com.system76.CosmicOsd` on a connection that serves no objects and never answers there. Since mz3 its
health is probed on `com.system76.CosmicOnScreenDisplay` (its application connection). Lesson for the
table in `services.rs`: a name being owned says nothing about Ping being answered on it; check each one on
a real session (`scripts/boot-check.sh`).

Since mz5 (2026-12-23):

- The panel and the notification service share a socket pair. When the panel restarts its applets by
  itself (any change of the applet list does that), the notification service keeps a dead socket and logs
  `Failed to notify applet` for every notification. The supervisor reads that line from the service's
  output and restarts the pair once with a new socket. It is a relink, not a failure: no failure is
  counted and nothing is reported.
- Process protection can be switched off by the user (`SetProtection`, kept in the ledger as `protection`,
  default on). Off: a failure is still classified, recorded and reported once ("Process protection is
  switched off"), and the part stays down until the user starts it or switches protection on again, which
  starts everything that was left down.
- `Status` (mz6) gives Settings the switch and four counts without it having to read the ledger.

Verified on stand-ins only so far; neither has been seen on the live session.

Not tested, or not built:

- A real login with the packaged (systemd, logind) build, and the HDR session.
- Dependency recovery between real components (none is declared; tested on stand-ins and for the
  compositor only).
- Dependency recovery on the live session of the maintainer (the guest below is a virtual machine).

Since mz10 (2026-12-26):

- **Every part ended in a real login** (virtual machine, SDDM, logind, systemd; `packaging/mesmerize-cosmic-session/tests/guest-recovery.py`):
  each of the 12 parts killed with SIGKILL, one after the other. All came back: 0.5 to 0.8 s for the nine with a bus name, 3.0 to
  3.5 s for those that only declare "has stayed up 3 s". Switched off by the user, a killed part stays down; switched on, it is started.
- **Recovery page** in Settings (System & accounts): the parts with their state and reasons, a Start button for one that is down.
- **Safe mode** (`mesmerize-safe-mode`): stock compositor and stock settings, without Flux and without what the user added to
  the login. The user's settings are never replaced: the desktop gets a folder of its own, everything else in it leads to the
  real one. Chosen on the login screen or in Settings, for one login; by itself after three logins in a row without a desktop.
- **Settings put back** by group (displays, look, panel, shortcuts), at the next login, into a backup that can be brought back.
- Windows across a compositor restart: [compositor-restart.md](compositor-restart.md).
- Session-preserving compositor recovery (investigation not started).
- **Desktop widgets** (28 December): the 13th protected part, where [Mesmer Widgets](https://github.com/TheAssFoundation/mesmer-widgets) is installed (`mesmerize-widgets`, the name this part keeps) and not in safe mode. Bus name
  `net.mesmerize.Widgets`; a hang is restarted; 1 GiB memory limit. Its systemd unit asks the ledger first (`ExecCondition`,
  `mesmerize-widgets protected`) and stays off when cosmic-session has it, so there is one supervisor. It watches its own engine and main
  loop (the bus library answers pings from another thread, so a ping alone would not notice) and takes the engine down with it.
  Tests: `tests/recovery_session.rs` and `frontend/tests/desktop/session.sh`, `protect.sh` of Mesmer Widgets.
- User services under systemd (Flux, Kron Shuffle, Ass Reconnect): still on their units'
  `Restart=` settings; not yet reviewed against the budget, quarantine and ledger requirements.
- Resource cost of the supervisor on a real session; notification appearance on the real desktop.
