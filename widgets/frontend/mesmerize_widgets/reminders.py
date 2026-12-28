"""Reminders for the desktop calendar.

A reminder is a date, a text and, optionally, a time. They are kept in ~/.config/mesmerize/reminders.json
(MESMERIZE_REMINDERS names another file, for tests). The calendar widget shades every day that has one, a
little darker than today's highlight, and a timed reminder also pops up as a notification when its time comes.
"""
import datetime
import json
import os
import re
import tempfile
import uuid

DEFAULT = os.path.join(os.path.expanduser('~'), '.config', 'mesmerize', 'reminders.json')
DATE = re.compile(r'^\d{4}-\d{2}-\d{2}$')
TIME = re.compile(r'^([01]\d|2[0-3]):[0-5]\d$')


class Problem(ValueError):
    """Something the person typed or a file holds that cannot be used; the text says what to do."""


def path():
    return os.environ.get('MESMERIZE_REMINDERS') or DEFAULT


def load(file=None):
    """The reminders as a list. A missing file is an empty list; a file that is not a list is an error, so that it is not overwritten."""
    file = file or path()
    try:
        with open(file, encoding='utf-8') as handle:
            entries = json.load(handle)
    except FileNotFoundError:
        return []
    except ValueError as error:
        raise Problem(f'{file} is not valid JSON ({error}). Fix or move it; nothing was changed.')
    if not isinstance(entries, list):
        raise Problem(f'{file} must hold a list of reminders. Nothing was changed.')
    return entries


def save(entries, file=None):
    """Writes the whole list at once: a temporary file, then renamed over the old one."""
    file = file or path()
    folder = os.path.dirname(file) or '.'
    os.makedirs(folder, exist_ok=True)
    handle, temporary = tempfile.mkstemp(dir=folder, prefix='.reminders-')
    with os.fdopen(handle, 'w', encoding='utf-8') as out:
        json.dump(entries, out, indent=1, ensure_ascii=False)
        out.write('\n')
    os.replace(temporary, file)


def add(date, text, time=None, file=None):
    """Adds one reminder and returns it. date is YYYY-MM-DD, time (optional) HH:MM in 24 hours."""
    if not DATE.match(date or ''):
        raise Problem('The date must look like 2027-01-15 (year, month, day).')
    try:
        datetime.date.fromisoformat(date)
    except ValueError:
        raise Problem(f'{date} is not a day of the calendar.')
    if time is not None and not TIME.match(time):
        raise Problem('The time must look like 09:30 (24 hours), or be left out.')
    text = ' '.join((text or '').split())
    if not text:
        raise Problem('A reminder needs a text.')
    entry = {'id': uuid.uuid4().hex[:8], 'date': date, 'text': text}
    if time is not None:
        entry['time'] = time
    entries = load(file)
    entries.append(entry)
    save(entries, file)
    return entry


def remove(identifier, file=None):
    """Removes the reminder with this id. Returns it, or raises Problem if there is none."""
    entries = load(file)
    for entry in entries:
        if isinstance(entry, dict) and entry.get('id') == identifier:
            entries.remove(entry)
            save(entries, file)
            return entry
    raise Problem(f'There is no reminder with the id {identifier}. `mesmerize-widgets remind list` shows them.')


def days(entries, year, month):
    """{day of month: [reminders]} for one month. Entries that do not read are left out, not shown as errors."""
    found = {}
    for entry in entries:
        try:
            day = datetime.date.fromisoformat(entry['date'])
        except (KeyError, ValueError, TypeError):
            continue
        if day.year == year and day.month == month:
            found.setdefault(day.day, []).append(entry)
    return found


def due(entries, now, shown=()):
    """The timed reminders of today whose time has come and that are not in `shown` (ids already announced)."""
    out = []
    for entry in entries:
        if not isinstance(entry, dict) or 'time' not in entry or entry.get('id') in shown:
            continue
        try:
            when = datetime.datetime.combine(datetime.date.fromisoformat(entry['date']),
                                             datetime.time.fromisoformat(entry['time']))
        except (KeyError, ValueError, TypeError):
            continue
        if when.date() == now.date() and when <= now:
            out.append(entry)
    return out


def describe(entry):
    """One line for a person: 'id  2027-01-15 09:30  text'."""
    when = entry.get('date', '?') + (' ' + entry['time'] if 'time' in entry else '')
    return f"{entry.get('id', '?')}  {when}  {entry.get('text', '')}"
