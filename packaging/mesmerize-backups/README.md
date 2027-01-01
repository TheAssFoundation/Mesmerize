# mesmerize-backups (backend for the Backups page)

One program, `mesmerize-backups`, behind the Backups page (handoff "HANDOFF Mesmerize Backups Page").
It reads the owner's plans in `~/.config/bup-plans/` and the state in `~/.local/state/bup-plans/`,
and never changes them.

    mesmerize-backups status [--json]          every plan: status in plain words, last save, next run
    mesmerize-backups run NAME                 back up one plan now (runs bup-plans --now NAME)
    mesmerize-backups list NAME [PATH] [--json]  files in the newest snapshot (default: the plan's first folder)
    mesmerize-backups restore NAME PATH DEST   copy PATH into a NEW folder DEST

Rules built in:
- "Backed up" comes from the newest save in the bup repository (its git log), not from the timer.
- A missing drive is shown as "Drive not connected"; restore then writes nothing.
- Restore refuses an existing destination and any path outside the plan's folders.

Tests: `python3 -I packaging/mesmerize-backups/tests/test_backups.py -v` (11 tests, throwaway repo under /tmp).

Status (1 Jan 2027): backend built and tested in the sandbox (11 of 11 pass). Checked read-only against the
owner's six real plans: same last-save dates as `bup-plans --status`.
Not built yet: the Settings page (Backups entry under System & accounts), per the handoff.
Next steps: the Settings patch (next free number after 0032), a nested-compositor test, the owner's look.
