# SPDX-License-Identifier: GPL-3.0-only
# Sourced at the top of a script that can stay silent for long, after ALIVE='what it does':
# on a terminal the script starts again under Mesmerize's step wrapper (packaging/mesmerize-update in the Mesmerize
# repository), which shows its output as before and a spinner with the seconds whenever nothing is printed.
# Without a terminal, or without the wrapper, nothing changes.
# STEP is the wrapper, or empty.
_here=$(dirname "$(readlink -f "$0")")
STEP=
for _s in "$_here/../../../../scripts/step" "$_here/../../../scripts/step" /usr/bin/mesmerize-step; do
  if [ -x "$_s" ]; then STEP=$_s; break; fi
done
if [ -z "${MESMERIZE_ALIVE:-}" ] && [ -n "$STEP" ] && [ -n "${ALIVE:-}" ] && [ -t 1 ]; then
  MESMERIZE_ALIVE=1 exec "$STEP" --verbose "$ALIVE" -- "$(readlink "/proc/$$/exe")" "$0" "$@"
fi
