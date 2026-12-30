#!/usr/bin/python3 -I
# SPDX-License-Identifier: GPL-3.0-only
"""AT-SPI audit of a running Mesmerize program: every control (switch, check, slider, button, ...) with its role,
accessible name, description, states and value, written as JSON. Read-only: it never presses anything.

    audit.py --app SUBSTRING --out FILE [--wait SECONDS] [--label TEXT]

Waits until an application whose name contains SUBSTRING is on the accessibility bus with controls in it, then dumps
them. Exit 0 when the dump was written, 3 when the application never appeared.
"""
import argparse, json, sys, time
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

# AT-SPI roles a person can operate; each needs a name for a screen reader to say what it is.
CONTROL_ROLES = {"toggle button", "check box", "radio button", "slider", "push button", "button", "spin button",
                 "combo box", "menu item", "check menu item", "link", "entry", "page tab", "switch"}
STATES = ["enabled", "sensitive", "focusable", "focused", "checked", "showing", "visible"]


def states_of(acc):
    try:
        state_set = acc.get_state_set()
    except Exception:
        return []
    names = []
    for name in STATES:
        try:
            if state_set.contains(getattr(Atspi.StateType, name.upper())):
                names.append(name)
        except AttributeError:
            pass
    return names


def value_of(acc):
    try:
        value = acc.query_value()
        return {"current": value.get_current_value(), "min": value.get_minimum_value(),
                "max": value.get_maximum_value()}
    except Exception:
        return None


def walk(acc, out, app, depth=0):
    if depth > 80:
        return
    try:
        role = acc.get_role_name()
        name = acc.get_name() or ""
        description = acc.get_description() or ""
        count = acc.get_child_count()
    except Exception:
        return
    if role in CONTROL_ROLES:
        out.append({"app": app, "role": role, "name": name, "description": description,
                    "states": states_of(acc), "value": value_of(acc) if role == "slider" else None,
                    "path_depth": depth})
    for index in range(count):
        try:
            child = acc.get_child_at_index(index)
        except Exception:
            continue
        if child is not None:
            walk(child, out, app, depth + 1)


def find_app(needle):
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is not None and needle.lower() in (app.get_name() or "").lower():
            return app
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--wait", type=float, default=90)
    parser.add_argument("--label", default="")
    args = parser.parse_args()
    Atspi.init()
    deadline = time.time() + args.wait
    app = None
    while time.time() < deadline:
        app = find_app(args.app)
        if app is not None and app.get_child_count() > 0:
            break
        time.sleep(1)
    if app is None:
        desktop = Atspi.get_desktop(0)
        seen = [desktop.get_child_at_index(i).get_name() for i in range(desktop.get_child_count())]
        print(f"application {args.app!r} not on the accessibility bus; applications seen: {seen}", file=sys.stderr)
        return 3
    time.sleep(4)  # let the first page lay out
    controls = []
    walk(app, controls, app.get_name())
    names = sorted({(c["app"]) for c in controls})
    report = {"label": args.label, "app": names, "controls": controls,
              "missing_name": [c for c in controls if not c["name"].strip()]}
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=1, ensure_ascii=False)
    print(f"{len(controls)} controls, {len(report['missing_name'])} without a name")
    return 0


if __name__ == "__main__":
    sys.exit(main())
