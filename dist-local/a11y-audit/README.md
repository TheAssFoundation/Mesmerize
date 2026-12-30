# Accessibility checks (ACC31)

- `check.py`: the regression check. Reads each Mesmerize program's accessibility tree (read-only) and fails on any control
  without an accessible name. Exit 0 pass, 1 unnamed control, 2 not checked (cannot be read). `--json FILE` writes a report.
  Run it after every change to the desktop's interface: `python3 -I dist-local/a11y-audit/check.py`.
- `audit.py`: dumps one program's controls (role, name, description, states, slider value) as JSON.
- `selftest.sh`: the checker must find the calibration window's unnamed switches and slider (nested session, private_net).
- `calib-gtk4.py` + `run-calibration.sh`: a GTK 4 calibration window (switch, slider, button) in the nested session.
- `run-settings.sh PAGE NAME`: opens a cosmic-settings page in the nested session and audits it. Currently finds no
  accessibility tree for cosmic-settings (see BACKLOG ACC31).
- The AT-SPI bus binaries are copied from the desktop to the chat's scratch folder (`/scratch/a11y-bin`), not the project.
