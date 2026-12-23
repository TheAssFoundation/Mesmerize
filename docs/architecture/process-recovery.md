# Mesmerize — Process Recovery Policy

**Status:** architecture policy, adopted 2026-12-23. It states how Mesmerize must behave; it is not yet
fully implemented (see [Where the code stands](#where-the-code-stands)).

If the user has enabled a persistent desktop service, its desired state remains running until the user explicitly disables it.

- Automatically recover failed processes independently.
- Preserve configuration and recoverable runtime state.
- Report what failed, why it failed if known, and whether recovery succeeded.
- Use bounded exponential backoff to prevent restart storms.
- Isolate repeated failures without disrupting unrelated services.
- Resume automatically when required dependencies become available.
- Never silently disable an enabled service.
- Respect intentional shutdown, logout, suspension and user-requested termination.
- Preserve diagnostic evidence across restarts.
- Never report successful recovery until functionality has been verified.

A process failure must not silently become a permanent change in user intent.

## Scope

The policy applies to every long-running part of the desktop that the user has switched on: session
components started by `cosmic-session` (panel, applets, notifications, settings daemon, background,
portal), user services (for example Kron Shuffle, Flux, Ass Reconnect) and the compositor itself.
New Mesmerize components and packaging changes are reviewed against it.

## Where the code stands

Read from the source at the `epoch-1.12.0` pins on 2026-12-23; nothing here was changed or tested for
this document.

| Policy line | Today |
|---|---|
| Recover failed processes | `cosmic-session` restarts its children through `launch-pad` (`set_max_restarts(usize::MAX)`, `cosmic-session/src/main.rs`). |
| Bounded exponential backoff | Exponential backoff starting at 10 ms is set; whether the delay has an upper bound and resets after a healthy run is not verified. |
| Isolate repeated failures | No per-service failure budget or quarantine: a component that always crashes is retried forever. |
| Compositor failure | A `cosmic-comp` crash stops every child and restarts the whole session (`cosmic-session/src/comp.rs`); open applications are lost. `cosmic-comp.service` has `Restart=never`. |
| Report what failed and why | Exit codes go to the journal only; the user is told nothing. |
| Verify before reporting recovery | No health checks: "the process started" is the only signal. |
| Dependencies, diagnostics, intent | Not modelled in `cosmic-session`; user systemd units each follow their own `Restart=` settings. |
