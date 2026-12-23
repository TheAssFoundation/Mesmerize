# Mesmerize — Process Recovery Policy

**Status:** architecture policy, adopted 2026-12-23; refinements approved by the owner the same day.
Implementation status is tracked in [Implementation status](#implementation-status). The audit of what
exists today is in [process-ownership.md](process-ownership.md).

**Core principle: user intent persists. Failures remain local wherever possible. Recovery is automatic
when safe. Every failure is explainable to the extent supported by evidence.**

## Policy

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

## Approved refinements

### Authoritative user intent

- Desired service state is kept separately from observed process state.
- Intentional shutdown is never inferred from exit code 0 or SIGTERM alone. It must come from an explicit
  lifecycle operation, a user action or an authoritative session transition.
- User-requested termination, logout and shutdown override every pending recovery operation.

### Quarantine and recovery

- Bounded restart budgets, capped exponential backoff, dependency-aware recovery and quarantine.
- Quarantine does not disable the service: the enabled intent is kept, destructive restart loops stop.
- Recovery from quarantine is allowed after the relevant dependency returns, after a package change, on an
  explicit Retry, or after a bounded retry interval.
- Failure budgets reset after a defined period of verified healthy operation.
- Failures are classified as dependency unavailability, memory pressure, configuration failure, binary
  failure or unknown, where evidence permits. A cause is never invented.

### Functional health

Every managed service declares its readiness and health criteria. These states are kept apart:

| State | Meaning |
|---|---|
| Process started | The process exists. Nothing else is known. |
| Service ready | The declared readiness criterion is met. |
| Service healthy | The declared health probe passes. |
| Service degraded | The service runs but readiness or health is failing. |
| Health unverified | No probe is declared or it has not run yet. |

- Probes are appropriate to the service. D-Bus name ownership or a Wayland global may establish readiness;
  they are not proof of complete functionality.
- Health checks are bounded, inexpensive and tolerate transient failures.

### State preservation

- Each service owns its persistent and recoverable runtime state.
- The supervisor preserves that state, coordinates recovery and never silently resets or overwrites
  configuration.
- State is persisted atomically where appropriate.

### Diagnostic safe mode

- Safe-mode testing is approved, with safeguards.
- The user's active configuration is never silently replaced by defaults. The original is preserved and
  degraded operation is clearly identified.
- Isolated diagnostic instances are preferred where practical.
- Potentially unsafe display or hardware settings are never applied automatically.

### Compositor recovery

- Compositor failure is a special architectural case.
- First: improve desktop-service recovery and restoration after a compositor failure.
- Separately: investigate session-preserving compositor recovery (Wayland connection lifetime, client
  reconnection, rendering resources, input state, application restoration).
- No claim that open applications or unsaved state survive a compositor failure until it is demonstrated.

### Supervision ownership

- Exactly one authoritative supervisor per managed service.
- Existing supervision mechanisms are reused wherever they meet the requirements. No redundant process
  supervisor is created.

### Central recovery ledger

One authoritative ledger holds, per service: desired and observed state; identity and version; failure
timestamp and classification; exit status or signal; restart attempts; backoff or quarantine state;
dependency status; readiness and health results; recovery duration; relevant package update information;
bounded diagnostic and core dump references.

- A concise native recovery interface is exposed through Mesmerize Settings.
- The user is notified when a failure affects functionality, recovery is prolonged, recovery fails or
  intervention is required.
- Notifications are deduplicated. Diagnostics are kept without flooding the desktop or filling storage.

### Qualification

- The existing process ownership and dependency graph is documented before implementation.
- An isolated fault-injection harness with deterministic regression tests covers: individual process
  failures, clean but unexpected exits, external termination, hangs, memory pressure, dependency loss,
  crash loops, concurrent recovery, configuration corruption, package updates, intentional shutdown, and
  races between recovery and a user-requested stop.
- The actual experimental HDR session is qualified only after the isolated tests pass, with a known-good
  bootable snapshot and a recovery route kept.
- Measured: actual functional recovery, lost state, recovery latency, resource consumption and collateral
  failures.
- Automatic recovery must not hide underlying defects.

## Scope

Every long-running part of the desktop that the user has switched on: session components started by
`cosmic-session`, user services run by systemd (for example Kron Shuffle, Flux, Ass Reconnect) and the
compositor. New Mesmerize components and packaging changes are reviewed against this policy.

## Implementation status

See the "Recovery" section of [process-ownership.md](process-ownership.md) for what is built, what was
tested and how, and what is still open.
