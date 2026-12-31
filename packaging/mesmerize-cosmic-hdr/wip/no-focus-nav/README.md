# Focus navigation removed (FOCUS29)

Removes the "Focus navigation" section (Focus follows cursor, its delay, Cursor follows focus) from
Settings > Desktop > Window management, and holds the compositor's three keys off, so they cannot come back.

- `cosmic-settings-0001-*.patch`: section, its page state, messages and every translation entry removed.
- `cosmic-comp-0001-*.patch`: the three keys are forced off after the config loads and later changes are ignored.
  The compositor code that reads them stays (it is dead while they are off).

Base: mesmerize/settings aa617c3fd (cosmic-settings) and mesmerize/auto-stack 95c96fe9e (cosmic-comp), the trees
the installed mesmerize-cosmic-hdr mz43-1 was built from. Check with `git apply --check` on those revisions.
Status, 31 December 2026: the Settings half is patch 0029 of `../../cosmic-settings`. For the compositor half see BACKLOG FOCUS29.
