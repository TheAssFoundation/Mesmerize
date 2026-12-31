"""What the widgets show, and what their buttons do.

`mesmerize-widgets watch` runs this. eww asks for a feed by name through mesmerize-widgets-feed; a feed works from the
first widget that asks until the last one is gone, so a widget taken off the desktop costs nothing. Whatever can report
a change by itself (the player, PipeWire, Flux, files) is listened to; only what cannot is looked at now and then.

A feed sends one JSON table per line. Where widgets of one kind can differ, the table has one entry per widget, by id.
"""
import calendar
import datetime
import hashlib
import json
import locale
import math
import os
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import unicodedata
import urllib.parse
import urllib.request
import zoneinfo
from pathlib import Path

import gi

gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf, Gio, GLib  # noqa: E402

from . import reminders  # noqa: E402
from .model import Layout, Problem, glass, scale  # noqa: E402

HOME = Path.home()
CONFIG = Path(os.environ.get('XDG_CONFIG_HOME') or HOME / '.config')
DATA = Path(os.environ.get('XDG_DATA_HOME') or HOME / '.local/share')
PROPS = 'org.freedesktop.DBus.Properties'
FLUX = ('io.github.franz_net.CosmicExtFlux1', '/io/github/franz_net/CosmicExtFlux')
AGENT = {'User-Agent': 'mesmerize-widgets'}


def output(*command, timeout=5):
    try:
        return subprocess.run(command, capture_output=True, text=True, timeout=timeout,
                              env={**os.environ, 'LC_ALL': 'C.UTF-8'}).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ''


def read(path, otherwise=''):
    try:
        return Path(path).read_text().strip()
    except (OSError, UnicodeDecodeError):
        return otherwise


def launch(*command):
    """Start a program that is not ours: in a scope of its own, so that it stays when the widgets are restarted. It has to be
    a scope: a service ends with its first process, and `gio launch` ends at once, which took the started program with it."""
    if shutil.which('systemd-run') and not os.environ.get('MESMERIZE_WIDGETS_TEST'):
        command = ('systemd-run', '--user', '--collect', '--quiet', '--scope', '--slice=app.slice', '--', *command)
    try:
        subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         start_new_session=True)
    except OSError as error:
        print(f'{command[0]}: {error}', flush=True)


class Bus:
    """D-Bus calls that never start a service and never raise."""

    def __init__(self, kind):
        self.kind, self._bus = kind, None

    @property
    def bus(self):
        if self._bus is None:
            self._bus = Gio.bus_get_sync(self.kind)
        return self._bus

    def call(self, name, path, interface, method, arguments=None):
        try:
            return self.bus.call_sync(name, path, interface, method, arguments, None,
                                      Gio.DBusCallFlags.NO_AUTO_START, 3000, None).unpack()
        except GLib.Error:
            return None

    def get(self, name, path, interface, key):
        return (self.call(name, path, PROPS, 'Get', GLib.Variant('(ss)', (interface, key))) or [None])[0]

    def listen(self, name, interface, path, heard):
        try:
            number = self.bus.signal_subscribe(name, interface, None, path, None, Gio.DBusSignalFlags.NONE, heard)
        except GLib.Error:
            return lambda: None
        return lambda: self.bus.signal_unsubscribe(number)


SESSION, SYSTEM = Bus(Gio.BusType.SESSION), Bus(Gio.BusType.SYSTEM)


class Feed:
    """One feed. `value` gives what to send now; `begin` starts listening; what it starts, `end` stops."""
    name = ''
    kinds = ()
    every = 0           # seconds between two looks; 0: only when something reports

    def __init__(self, server):
        self.server, self.stops, self.line, self.waiting = server, [], None, None

    def mine(self):
        """[(id, settings)] of the widgets this feed is for."""
        layout = self.server.layout
        return [(widget.id, layout.settings_of(widget)) for widget in layout.known() if widget.kind in self.kinds]

    def start(self):
        self.line = None
        self.begin()
        if self.every:
            self.tick_in()
        self.say()

    def tick_in(self):
        # in step with the clock on the wall, so that a clock changes when the second does
        wait = int(1000 * (self.every - time.time() % self.every)) + 5
        number = [0]

        def tick():
            self.stops.remove(stop)
            self.say()
            self.tick_in()
            return GLib.SOURCE_REMOVE

        def stop():
            GLib.source_remove(number[0])
        number[0] = GLib.timeout_add(wait, tick)
        self.stops.append(stop)

    def begin(self):
        pass

    def end(self):
        for stop in self.stops:
            stop()
        self.stops, self.waiting = [], None

    def soon(self, *_):
        """Several reports in a row are one change."""
        if self.waiting is None:
            def now():
                self.stops.remove(stop)
                self.waiting = None
                self.say()
                return GLib.SOURCE_REMOVE
            self.waiting = GLib.timeout_add(60, now)

            def stop(number=self.waiting):
                GLib.source_remove(number)
            self.stops.append(stop)

    def say(self):
        try:
            line = json.dumps(self.value())
        except Exception as error:      # one widget's trouble is not the others'
            print(f'{self.name}: {type(error).__name__}: {error}', flush=True)
            return
        if line != self.line:
            self.line = line
            self.server.send(self.name, line)

    def value(self):
        return {}

    def do(self, name, what, *rest):
        pass


def line(text, most=200):
    """A name from outside, as one line that is not endless: the widget cuts it further, the text under the pointer shows this."""
    text = ' '.join(str(text)[:4000].split())
    return text if len(text) <= most else text[:most].rstrip() + '…'


def breakable(text):
    """Very long words get places where a line may end (a space of no width) after every sixth letter, so that none runs over
    the edge, not even of W's. What is one sign to the eye (accents, a family of emoji) is never taken apart."""
    def parts(word):
        signs = []
        for letter in word[0]:
            if signs and (unicodedata.category(letter) in ('Mn', 'Me', 'Mc', 'Cf') or signs[-1][-1] == '\u200d'
                          or '\U0001f3fb' <= letter <= '\U0001f3ff' or '\U0001f1e6' <= letter <= '\U0001f1ff' and len(signs[-1]) == 1
                          and '\U0001f1e6' <= signs[-1] <= '\U0001f1ff'):
                signs[-1] += letter
            else:
                signs.append(letter)
        return '\u200b'.join(''.join(signs[at:at + 6]) for at in range(0, len(signs), 6))
    def wide(word):
        return sum(1 + 0.7 * (letter in 'mwMW@%' or unicodedata.east_asian_width(letter) in 'WF') + 0.2 * letter.isupper() for letter in word[0])
    return re.sub(r'\S{7,}', lambda word: parts(word) if wide(word) > 12 else word[0], text)


class Settings(Feed):
    """The settings of every widget, and how large it is drawn."""
    name = 'set'

    def value(self):
        layout = self.server.layout
        return {widget.id: {**{key: breakable(value) if key == 'text' else value for key, value in layout.settings_of(widget).items()},
                            'scale': round(scale(widget, layout.kind(widget)), 3), 'solid': not glass()}
                for widget in layout.known()}


# time

def moment(zone):
    try:
        return datetime.datetime.now(zoneinfo.ZoneInfo(zone)) if zone else datetime.datetime.now()
    except (zoneinfo.ZoneInfoNotFoundError, ValueError, OSError):
        return datetime.datetime.now()


def city(zone):
    return zone.rsplit('/', 1)[-1].replace('_', ' ')


def turned(part):
    """A hand turned by this part of the circle, for eww's transform. That turns around the top left corner, so the hand is
    moved, too, by what brings the middle of the square face back to the middle."""
    angle = 2 * math.pi * part
    return {'at': round(100 * part, 2), 'x': f'{50 * (math.cos(angle) + math.sin(angle) - 1):.3f}%',
            'y': f'{50 * (math.cos(angle) - math.sin(angle) - 1):.3f}%'}


class Clock(Feed):
    name, kinds, every = 'clock', ('clock', 'analog'), 1

    def value(self):
        faces = {}
        for name, chosen in self.mine():
            now = moment(chosen.get('zone', ''))
            twelve = chosen.get('hours') == '12'
            time_text = now.strftime('%I:%M').lstrip('0') if twelve else now.strftime('%H:%M')
            seconds = bool(chosen.get('seconds'))
            faces[name] = {
                'time': time_text + (now.strftime(':%S') if seconds else ''),
                'half': now.strftime('%p') if twelve else '',
                'date': f'{now:%A, %B} {now.day}', 'city': city(chosen.get('zone', '')),
                'hour': turned((now.hour % 12 + now.minute / 60) / 12),
                'minute': turned((now.minute + (now.second // 10 / 6 if seconds else 0)) / 60),
                'second': turned(now.second / 60) if seconds else None}
        return faces


class Calendar(Feed):
    name, kinds, every = 'month', ('calendar',), 60

    def begin(self):
        self.turned = {}        # id: months away from this one

    def value(self):
        today, pages = datetime.date.today(), {}
        entries = self.reminders()
        for name, chosen in self.mine():
            count = today.year * 12 + today.month - 1 + self.turned.get(name, 0)
            year, month = count // 12, count % 12 + 1
            first = 0 if chosen.get('monday') else 6
            weeks = calendar.Calendar(first).monthdatescalendar(year, month)
            marked = reminders.days(entries, year, month)

            def look(day):
                words = ['day']
                if day == today:
                    words.append('today')
                elif day.month != month:
                    words.append('other')
                if day.month == month and day.day in marked:
                    words.append('event')   # a darker day: see eww.scss
                return ' '.join(words)

            def tip(day):
                """What a hover on the day says: its reminders, one a line. Empty when there are none."""
                if day.month != month:
                    return ''
                return '\n'.join(' '.join(part for part in (entry.get('time'), entry.get('text')) if part)
                                 for entry in marked.get(day.day, []))

            pages[name] = {
                'title': f'{calendar.month_name[month]} {year}', 'now': not self.turned.get(name),
                'names': [calendar.day_abbr[(first + day) % 7][:2] for day in range(7)],
                'weeks': [[{'day': str(day.day), 'look': look(day), 'tip': tip(day)} for day in week]
                          for week in weeks]}
        return pages

    def reminders(self):
        """The reminders. A timed one whose time has come is shown as a notification once (ids kept in the runtime folder)."""
        try:
            entries = reminders.load()
        except reminders.Problem as problem:
            print(f'reminders: {problem}', file=sys.stderr)
            return []
        kept = Path(self.server.runtime) / 'reminders-shown.json'
        try:
            shown = set(json.loads(read(kept, '[]')))
        except ValueError:
            shown = set()
        for entry in reminders.due(entries, datetime.datetime.now(), shown):
            output('notify-send', '--app-name=Mesmerize', 'Reminder', entry.get('text', ''))
            shown.add(entry.get('id'))
        shown &= {entry.get('id') for entry in entries if isinstance(entry, dict)}
        kept.parent.mkdir(parents=True, exist_ok=True)
        kept.write_text(json.dumps(sorted(shown)))
        return entries

    def do(self, name, what, *rest):
        by = {'next': 1, 'previous': -1}.get(what)
        self.turned[name] = min(1200, max(-1200, self.turned.get(name, 0) + by)) if by else 0
        self.say()


class Timer(Feed):
    """Counts down. What runs is kept in the runtime folder, so a restart of the widgets does not stop the tea."""
    name, kinds, every = 'timer', ('timer',), 1

    def begin(self):
        self.path = Path(self.server.runtime) / 'timers.json'
        try:
            self.runs = json.loads(read(self.path, '{}'))
        except ValueError:
            self.runs = {}

    def one(self, name, chosen):
        whole = 60 * int(chosen.get('minutes', 25))
        run = self.runs.get(name)
        if not run or run['whole'] != whole and not run.get('end'):
            run = self.runs[name] = {'whole': whole, 'left': whole, 'end': None}
        return run

    def value(self):
        shown = {}
        for name, chosen in self.mine():
            run = self.one(name, chosen)
            left = max(0, math.ceil(run['end'] - time.time())) if run['end'] else run['left']
            if run['end'] and left == 0:
                run.update(end=None, left=run['whole'])
                self.keep()
                subprocess.Popen(['notify-send', '--app-name=Timer', '--icon=alarm-symbolic', 'Time is up',
                                  f'{run["whole"] // 60} minutes are over.'])
                if chosen.get('sound') and shutil.which('pw-play'):
                    subprocess.Popen(['pw-play', '/usr/share/sounds/freedesktop/stereo/complete.oga'],
                                     stderr=subprocess.DEVNULL)
                left = run['whole']
            hours, minutes = divmod(left // 60, 60)
            shown[name] = {'left': (f'{hours}:{minutes:02}' if hours else f'{minutes}') + f':{left % 60:02}',
                           'part': round(100 * left / run['whole'], 1), 'runs': bool(run['end']),
                           'icon': f'media-playback-{"pause" if run["end"] else "start"}-symbolic'}
        return shown

    def keep(self):
        self.path.write_text(json.dumps(self.runs))

    def do(self, name, what, *rest):
        run = self.runs.get(name)
        if not run:
            return
        if what == 'reset':
            run.update(end=None, left=run['whole'])
        elif what == 'more':
            run['left'] += 300
            run['whole'] = max(run['whole'], run['left'])
            if run['end']:
                run['end'] += 300
                run['whole'] = max(run['whole'], math.ceil(run['end'] - time.time()))
        elif run['end']:
            run.update(left=max(1, math.ceil(run['end'] - time.time())), end=None)
        else:
            run['end'] = time.time() + run['left']
        self.keep()
        self.say()


# weather and sky

SKY = {0: ('Clear', 'clear'), 1: ('Mostly clear', 'few-clouds'), 2: ('Partly cloudy', 'few-clouds'),
       3: ('Overcast', 'overcast'), 45: ('Fog', 'fog'), 48: ('Icy fog', 'fog'), 51: ('Light drizzle', 'showers-scattered'),
       53: ('Drizzle', 'showers-scattered'), 55: ('Heavy drizzle', 'showers'), 56: ('Freezing drizzle', 'showers'),
       57: ('Freezing drizzle', 'showers'), 61: ('Light rain', 'showers-scattered'), 63: ('Rain', 'showers'),
       65: ('Heavy rain', 'showers'), 66: ('Freezing rain', 'showers'), 67: ('Freezing rain', 'showers'),
       71: ('Light snow', 'snow'), 73: ('Snow', 'snow'), 75: ('Heavy snow', 'snow'), 77: ('Snow grains', 'snow'),
       80: ('Light showers', 'showers-scattered'), 81: ('Showers', 'showers'), 82: ('Heavy showers', 'showers'),
       85: ('Snow showers', 'snow'), 86: ('Snow showers', 'snow'), 95: ('Thunderstorm', 'storm'),
       96: ('Thunder and hail', 'storm'), 99: ('Thunder and hail', 'storm')}


def sky(code, day=True):
    text, icon = SKY.get(code, ('', 'overcast'))
    night = '-night' if not day and icon in ('clear', 'few-clouds') else ''
    return text, f'weather-{icon}{night}-symbolic'


def fahrenheit(chosen):
    unit = chosen.get('unit', 'auto')
    if unit == 'auto':
        return (locale.getlocale(locale.LC_TIME)[0] or os.environ.get('LANG', '')).startswith('en_US')
    return unit == 'f'


def place_of(chosen):
    """(latitude, longitude, name) or None. Without a place of its own a widget uses the one of the whole desktop."""
    place = chosen.get('place')
    if isinstance(place, dict) and 'lat' in place and 'lon' in place:
        return float(place['lat']), float(place['lon']), str(place.get('name', ''))
    numbers = re.findall(r'-?\d+(?:\.\d+)?', read(CONFIG / 'mesmerize/weather-location'))
    return (float(numbers[0]), float(numbers[1]), '') if len(numbers) >= 2 else None


class Weather(Feed):
    """open-meteo.com, no account. The place is sent rounded to about a kilometre and nothing else is."""
    name, kinds, every = 'weather', ('weather',), 60
    FRESH, AGAIN = 900, 120

    def begin(self):
        self.known, self.asked = getattr(self, 'known', {}), {}

    def ask(self, spot):
        if time.time() < self.asked.get(spot, 0):
            return
        self.asked[spot] = time.time() + self.AGAIN
        url = os.environ.get('MESMERIZE_WEATHER_URL', 'https://api.open-meteo.com/v1/forecast') + '?' + urllib.parse.urlencode({
            'latitude': spot[0], 'longitude': spot[1], 'timezone': 'auto', 'forecast_days': 5,
            'current': 'temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m',
            'daily': 'weather_code,temperature_2m_max,temperature_2m_min'}, safe=',')

        def fetch():
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=15) as answer:
                    data = json.load(answer)
                data['current']['temperature_2m'], data['daily']['time']
            except (OSError, ValueError, KeyError, TypeError):
                return
            GLib.idle_add(got, data)

        def got(data):
            self.known[spot] = data
            self.asked[spot] = time.time() + self.FRESH
            self.say()
            return GLib.SOURCE_REMOVE
        threading.Thread(target=fetch, daemon=True).start()

    def value(self):
        shown = {}
        for name, chosen in self.mine():
            place = place_of(chosen)
            if not place:
                shown[name] = {'temperature': '--', 'text': 'No place chosen', 'more': 'Edit widgets, then its settings',
                               'icon': 'weather-overcast-symbolic', 'place': '', 'days': []}
                continue
            spot = (round(place[0], 2), round(place[1], 2))
            self.ask(spot)
            data = self.known.get(spot)
            if not data:
                shown[name] = {'temperature': '--', 'text': 'Waiting for the weather', 'more': '',
                               'icon': 'weather-overcast-symbolic', 'place': place[2], 'days': []}
                continue
            f = fahrenheit(chosen)

            def degrees(celsius):
                return f'{round(celsius * 9 / 5 + 32 if f else celsius)}°'
            now, daily = data['current'], data['daily']
            text, icon = sky(now['weather_code'], now.get('is_day', 1))
            wind = f'{round(now["wind_speed_10m"] / 1.609)} mph' if f else f'{round(now["wind_speed_10m"])} km/h'
            days = []
            for number, day in list(enumerate(daily['time']))[1:5]:
                days.append({'name': f'{datetime.date.fromisoformat(day):%a}', 'icon': sky(daily['weather_code'][number])[1],
                             'high': degrees(daily['temperature_2m_max'][number]),
                             'low': degrees(daily['temperature_2m_min'][number])})
            shown[name] = {'temperature': degrees(now['temperature_2m']) + ('F' if f else 'C'), 'text': text, 'icon': icon,
                           'more': f'Feels like {degrees(now["apparent_temperature"])}  ·  {now["relative_humidity_2m"]} %  ·  {wind}',
                           'place': line(place[2]), 'days': days}
        return shown


def sun_times(day, latitude, longitude):
    """Sunrise and sunset as UTC moments (NOAA's short formula, good to a minute or two); None on a polar day or night."""
    n = (day - datetime.date(2000, 1, 1)).days - longitude / 360
    anomaly = math.radians((357.5291 + 0.98560028 * n) % 360)
    centre = 1.9148 * math.sin(anomaly) + 0.02 * math.sin(2 * anomaly) + 0.0003 * math.sin(3 * anomaly)
    along = math.radians((math.degrees(anomaly) + centre + 180 + 102.9372) % 360)
    noon = n + 0.0053 * math.sin(anomaly) - 0.0069 * math.sin(2 * along)
    down = math.asin(math.sin(along) * math.sin(math.radians(23.44)))
    high = math.radians(latitude)
    part = (math.sin(math.radians(-0.833)) - math.sin(high) * math.sin(down)) / (math.cos(high) * math.cos(down))
    if abs(part) > 1:
        return None
    half = math.degrees(math.acos(part)) / 360
    base = datetime.datetime(2000, 1, 1, 12, tzinfo=datetime.timezone.utc)
    return tuple(base + datetime.timedelta(days=noon + side * half) for side in (-1, 1))


MOONS = ('New moon', 'Waxing crescent', 'First quarter', 'Waxing gibbous', 'Full moon', 'Waning gibbous', 'Last quarter',
         'Waning crescent')


def moon(now):
    """(name, sign, how much is lit in %) at a UTC moment."""
    age = ((now - datetime.datetime(2000, 1, 6, 18, 14, tzinfo=datetime.timezone.utc)).total_seconds() / 86400) % 29.530588853
    part = age / 29.530588853
    number = int(part * 8 + 0.5) % 8
    return MOONS[number], chr(0x1F311 + number), round(50 * (1 - math.cos(2 * math.pi * part)))


class Sky(Feed):
    name, kinds, every = 'sky', ('sky',), 60

    def value(self):
        shown, now = {}, datetime.datetime.now(datetime.timezone.utc)
        for name, chosen in self.mine():
            phase, sign, lit = moon(now)
            entry = shown[name] = {'moon': phase, 'sign': sign, 'lit': f'{lit} % lit', 'rise': '--', 'set': '--', 'part': 0,
                                   'text': 'No place chosen'}
            place = place_of(chosen)
            if not place:
                continue
            times = sun_times(datetime.date.today(), place[0], place[1])
            if not times:
                entry['text'] = 'No sunrise today'
                continue
            twelve = chosen.get('hours') == '12'
            local = [moment.astimezone() for moment in times]
            entry['rise'], entry['set'] = (f'{one:%I:%M %p}'.lstrip('0') if twelve else f'{one:%H:%M}' for one in local)
            whole, gone = (times[1] - times[0]).total_seconds(), (now - times[0]).total_seconds()
            entry['part'] = round(min(100, max(0, 100 * gone / whole)))
            left = whole - gone
            entry['text'] = ('The sun is not up yet' if gone < 0 else 'The sun has set' if left < 0 else
                             f'{int(left // 3600)} h {int(left % 3600 // 60)} min of daylight left')
        return shown


# the computer

class System(Feed):
    name, kinds, every = 'system', ('system',), 2

    def begin(self):
        self.last = None
        cards = [Path(card) for card in sorted(Path('/sys/class/drm').glob('card[0-9]*/device')) if (card / 'gpu_busy_percent').exists()]
        self.card = max(cards, key=lambda card: int(read(card / 'mem_info_vram_total', '0') or 0), default=None)
        self.heat = {}
        for sensor in Path('/sys/class/hwmon').glob('hwmon*'):
            name = read(sensor / 'name')
            if name in ('k10temp', 'coretemp', 'zenpower', 'cpu_thermal') and (sensor / 'temp1_input').exists():
                self.heat.setdefault('cpu', sensor / 'temp1_input')
        if self.card:
            self.heat.update({'gpu': one for one in self.card.glob('hwmon/hwmon*/temp1_input')})

    def value(self):
        numbers = [int(part) for part in read('/proc/stat').split('\n', 1)[0].split()[1:9]]
        idle, whole = numbers[3] + numbers[4], sum(numbers)
        busy = 0
        if self.last and whole > self.last[1]:
            busy = 100 * (1 - (idle - self.last[0]) / (whole - self.last[1]))
        self.last = idle, whole
        memory = {row.split(':')[0]: int(row.split()[1]) for row in read('/proc/meminfo').splitlines()[:5]}
        used = memory['MemTotal'] - memory['MemAvailable']

        def degrees(which):
            text = read(self.heat[which]) if which in self.heat else ''
            return f'{round(int(text) / 1000)} °C' if text.lstrip('-').isdigit() else ''

        def of(part, all_of_it):
            return {'part': round(100 * part / all_of_it) if all_of_it else 0,
                    'more': f'{part / 2 ** 30:.0f} of {all_of_it / 2 ** 30:.0f} GB'}
        card = {name: int(read(self.card / file, '0') or 0) for name, file in
                (('busy', 'gpu_busy_percent'), ('used', 'mem_info_vram_used'), ('all', 'mem_info_vram_total'))} if self.card else None
        return {'cpu': {'part': round(busy), 'more': degrees('cpu')},
                'gpu': {'part': card['busy'] if card else 0, 'more': degrees('gpu') if card else 'None found'},
                'memory': of(1024 * used, 1024 * memory['MemTotal']),
                'video': of(card['used'], card['all']) if card else {'part': 0, 'more': 'None found'}}


def speed(rate):
    for unit in ('B/s', 'kB/s', 'MB/s', 'GB/s'):
        if rate < 1000 or unit == 'GB/s':
            return f'{rate:.0f} {unit}' if rate >= 10 or unit == 'B/s' else f'{rate:.1f} {unit}'
        rate /= 1000


class Traffic(Feed):
    name, kinds, every = 'traffic', ('traffic',), 1

    def begin(self):
        self.last = None

    def value(self):
        down = up = 0
        for row in read('/proc/net/dev').splitlines()[2:]:
            card, numbers = row.split(':', 1)
            if os.path.exists(f'/sys/class/net/{card.strip()}/device'):         # real cards; not lo, bridges, tunnels
                parts = numbers.split()
                down, up = down + int(parts[0]), up + int(parts[8])
        now, last = time.monotonic(), self.last
        self.last = now, down, up
        rates = [max(0, (new - old) / (now - last[0])) for new, old in ((down, last[1]), (up, last[2]))] if last else [0, 0]
        return {'down': round(rates[0]), 'up': round(rates[1]), 'down_text': speed(rates[0]), 'up_text': speed(rates[1])}


class Drives(Feed):
    name, kinds, every = 'drives', ('drives',), 60

    def value(self):
        seen, drives = set(), []
        for row in read('/proc/self/mounts').splitlines():
            device, where, system = row.split()[:3]
            where = where.encode().decode('unicode_escape')
            if not device.startswith('/dev/') or device in seen or system in ('squashfs', 'iso9660') or where.startswith('/boot'):
                continue
            seen.add(device)
            try:
                room = os.statvfs(where)
            except OSError:
                continue
            whole, free = room.f_blocks * room.f_frsize, room.f_bavail * room.f_frsize
            if whole < 4e9:
                continue
            name = 'System' if where == '/' else os.path.basename(where)
            if re.fullmatch(r'[0-9a-fA-F-]{16,}', name):
                name = f'{whole / 1e12:.0f} TB drive' if whole >= 1e12 else f'{whole / 1e9:.0f} GB drive'
            drives.append({'name': line(name), 'where': where, 'part': round(100 * (1 - free / whole)),
                           'more': f'{free / 1e12:.1f} TB free' if free >= 1e12 else f'{free / 1e9:.0f} GB free'})
        return {'drives': drives[:4]}

    def do(self, name, what, *rest):
        if what == 'open' and rest and any(rest[0] == drive['where'] for drive in self.value()['drives']):
            launch('gio', 'open', rest[0])


# music and pictures

class Music(Feed):
    name, kinds = 'music', ('music',)
    PLAYER, PATH = 'org.mpris.MediaPlayer2.Player', '/org/mpris/MediaPlayer2'

    def begin(self):
        self.last, self.covers, self.clock = '', {}, None
        self.stops.append(SESSION.listen(None, PROPS, self.PATH, self.soon))
        self.stops.append(SESSION.listen(None, self.PLAYER, self.PATH, self.soon))
        self.stops.append(SESSION.listen('org.freedesktop.DBus', 'org.freedesktop.DBus', None,
                                         lambda *a: self.soon() if a[5].unpack()[0].startswith('org.mpris.') else None))

    def end(self):
        super().end()
        self.clock = None

    def player(self):
        """The player that plays; else the one that last did; else any. (its name, everything it says)"""
        names = [name for name in (SESSION.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
                                                'ListNames') or [[]])[0] if name.startswith('org.mpris.MediaPlayer2.')]
        best = None
        for name in names:
            says = (SESSION.call(name, self.PATH, PROPS, 'GetAll', GLib.Variant('(s)', (self.PLAYER,))) or [None])[0]
            if not says:
                continue
            rank = (says.get('PlaybackStatus') == 'Playing', bool(says.get('Metadata', {}).get('xesam:title')), name == self.last)
            if best is None or rank > best[0]:
                best = rank, name, says
        self.last = best[1] if best else ''
        return best[1:] if best else (None, {})

    def cover(self, address):
        """A picture file for what the player calls the cover. Fetched once when it is on the web."""
        if not address:
            return ''
        if address.startswith('file://'):
            path = urllib.parse.unquote(address[7:])
            return path if os.path.isfile(path) else ''
        if not address.startswith(('http://', 'https://')):
            return ''
        if address not in self.covers:
            self.covers[address] = ''
            path = self.server.scratch('cover', address)

            def fetch():
                try:
                    with urllib.request.urlopen(urllib.request.Request(address, headers=AGENT), timeout=15) as answer:
                        data = answer.read(8_000_000)
                    path.write_bytes(data)
                except (OSError, ValueError):
                    return
                GLib.idle_add(got)

            def got():
                self.covers[address] = str(path)
                self.say()
                return GLib.SOURCE_REMOVE
            threading.Thread(target=fetch, daemon=True).start()
        return self.covers[address]

    def value(self):
        name, says = self.player()
        track, plays = says.get('Metadata', {}), says.get('PlaybackStatus') == 'Playing'
        if plays and self.clock is None:                # only a playing song moves on
            def tick():
                self.clock = None
                self.stops.remove(stop)
                self.say()
                return GLib.SOURCE_REMOVE
            self.clock = GLib.timeout_add(1000, tick)

            def stop(number=self.clock):
                GLib.source_remove(number)
            self.stops.append(stop)
        long, at = track.get('mpris:length') or 0, SESSION.get(name, self.PATH, self.PLAYER, 'Position') or 0 if name else 0

        def minutes(length):
            seconds = int(length) // 1_000_000
            hours, minutes = divmod(seconds // 60, 60)
            return f'{hours}h{minutes:02}' if hours else f'{minutes}:{seconds % 60:02}'
        return {'there': bool(name), 'plays': plays, 'title': line(track.get('xesam:title') or ('Nothing is playing' if not name else 'Unknown')),
                'artist': line(', '.join(track.get('xesam:artist') or []) or track.get('xesam:album') or ''),
                'cover': self.cover(track.get('mpris:artUrl')), 'part': round(100 * at / long, 1) if long > 0 else 0,
                'at': minutes(at) if long > 0 else '', 'long': minutes(long) if long > 0 else '',
                'icon': f'media-playback-{"pause" if plays else "start"}-symbolic'}

    def do(self, name, what, *rest):
        method = {'play': 'PlayPause', 'next': 'Next', 'previous': 'Previous'}.get(what)
        player, says = self.player()
        if player and method:
            SESSION.call(player, self.PATH, self.PLAYER, method)
        elif player and what == 'seek' and rest:
            track = says.get('Metadata', {})
            if track.get('mpris:length') and track.get('mpris:trackid'):
                try:
                    to = int(track['mpris:length'] * min(100, max(0, float(rest[0]))) / 100)
                except ValueError:
                    return
                SESSION.call(player, self.PATH, self.PLAYER, 'SetPosition', GLib.Variant('(ox)', (track['mpris:trackid'], to)))
        self.soon()


class Wallpaper(Feed):
    """The moving wallpaper: Flux plays it, Kron Shuffle picks the next one."""
    name, kinds, UNIT = 'wallpaper', ('wallpaper',), 'kron-shuffle'

    def begin(self):
        self.stops.append(SESSION.listen(FLUX[0], PROPS, FLUX[1],
                                         lambda *a: self.soon() if {'Playing', 'Source'} & a[5].unpack()[1].keys() else None))
        number = Gio.bus_watch_name(Gio.BusType.SESSION, FLUX[0], Gio.BusNameWatcherFlags.NONE, self.soon, self.soon)
        self.stops.append(lambda: Gio.bus_unwatch_name(number))

    def shuffles(self):
        return output('systemctl', '--user', 'is-active', self.UNIT).strip() == 'active'

    def value(self):
        says = (SESSION.call(*FLUX, PROPS, 'GetAll', GLib.Variant('(s)', (FLUX[0],))) or [{}])[0]
        source, plays = says.get('Source') or '', bool(says.get('Playing'))
        return {'there': bool(says), 'plays': plays, 'shuffles': self.shuffles(),
                'name': line(Path(source).stem) if source else 'No moving wallpaper',
                'state': 'Playing' if plays else 'Paused' if says else 'Flux is not running',
                'icon': f'media-playback-{"pause" if plays else "start"}-symbolic'}

    def do(self, name, what, *rest):
        if what == 'play':
            SESSION.call(*FLUX, FLUX[0], 'Pause' if self.value()['plays'] else 'Play')
        elif what == 'next':
            if self.shuffles():
                output('systemctl', '--user', 'kill', '--signal=SIGUSR1', self.UNIT)
        elif what == 'shuffle':
            output('systemctl', '--user', 'stop' if self.shuffles() else 'start', self.UNIT)
        self.soon()


PICTURES = ('.jpg', '.jpeg', '.png', '.webp')


class Photo(Feed):
    """One picture after the other from a folder, made small once so that eww never loads a 40 megapixel file."""
    name, kinds, every = 'photo', ('photo',), 10

    def begin(self):
        self.seen, self.busy = getattr(self, 'seen', {}), set()        # id: (folder, picture, until, small file)

    def value(self):
        return {name: {'file': self.current(name, chosen), 'folder': self.folder(chosen).name}
                for name, chosen in self.mine()}

    @staticmethod
    def folder(chosen):
        return Path(chosen.get('folder') or '/usr/share/backgrounds').expanduser()

    def current(self, name, chosen):
        folder = str(self.folder(chosen))
        was = self.seen.get(name)
        if not was or was[0] != folder or time.time() >= was[2]:
            self.turn(name, folder, 60 * int(chosen.get('minutes', 10)), was[1] if was and was[0] == folder else '')
        was = self.seen.get(name)
        return was[3] if was and was[0] == folder else ''

    def turn(self, name, folder, wait, last):
        if name in self.busy:
            return
        self.busy.add(name)

        def work():
            small, chosen = '', ''
            files = []
            for base, _folders, names in os.walk(folder):
                files += [os.path.join(base, one) for one in names if one.lower().endswith(PICTURES)]
                if len(files) > 20000:
                    break
            files.sort()
            if files:
                chosen = files[(files.index(last) + 1) % len(files) if last in files else int(time.time()) % len(files)]
                path = self.server.scratch('photo', chosen, '.jpg')
                try:
                    if not path.exists():
                        picture = GdkPixbuf.Pixbuf.new_from_file_at_scale(chosen, 1600, 1600, True)
                        picture.apply_embedded_orientation().savev(str(path), 'jpeg', ['quality'], ['90'])
                    small = str(path)
                except GLib.Error:
                    small = ''
            GLib.idle_add(done, chosen, small)

        def done(chosen, small):
            self.busy.discard(name)
            self.seen[name] = folder, chosen, time.time() + (wait if small else 5 if chosen else 60), small
            self.say()
            return GLib.SOURCE_REMOVE
        threading.Thread(target=work, daemon=True).start()

    def do(self, name, what, *rest):
        if what == 'next' and name in self.seen:
            folder, picture, _until, small = self.seen[name]
            self.seen[name] = folder, picture, 0, small
            self.say()


# things to start

def application(name):
    try:
        found = Gio.DesktopAppInfo.new(name)
    except TypeError:
        found = None
    if not found:
        return None
    icon = found.get_icon()
    return {'id': name, 'name': line(found.get_display_name()), 'icon': icon.to_string() if icon else 'application-x-executable'}


def usual_applications():
    names = []
    for kind in ('inode/directory', 'x-scheme-handler/https'):
        found = Gio.AppInfo.get_default_for_type(kind, False)
        if found:
            names.append(found.get_id())
    names += ['com.system76.CosmicTerm.desktop', 'steam.desktop', 'com.system76.CosmicSettings.desktop',
              'com.system76.CosmicEdit.desktop']
    return [name for name in dict.fromkeys(names) if application(name)][:4]


GENERIC_ICON = '/usr/share/icons/Cosmic/scalable/apps/application-default.svg'   # drawn when the theme has no such icon


def icon_known(name):
    """Whether the desktop's icon theme has this icon (False when there is no theme to ask)."""
    try:
        gi.require_version('Gtk', '3.0')
        from gi.repository import Gtk
        theme = Gtk.IconTheme.get_default()
        return bool(theme and theme.has_icon(name))
    except (ImportError, ValueError, AttributeError):
        return False


def picture_css(name):
    """What to draw for an icon, which may be a name or a file. A name the theme does not have (the owner's theme lacks
    utilities-terminal, for one) draws the generic icon instead of the theme's broken-image mark."""
    if name.startswith('/'):
        return "url('" + urllib.parse.quote('file://' + name, safe=':/') + "')"
    clean = re.sub('[^A-Za-z0-9._+-]', '', name)
    if clean and (icon_known(clean) or not os.path.exists(GENERIC_ICON)):
        return f"-gtk-icontheme('{clean}')"
    return "url('" + urllib.parse.quote('file://' + GENERIC_ICON, safe=':/') + "')"


CRATE = os.environ.get('MESMERIZE_CRATE') or shutil.which('crate') or '/usr/local/bin/crate'


def crate_apps():
    """The apps of the crate app window, as the crate command lists them (settings and state only; nothing is started)."""
    try:
        done = subprocess.run([CRATE, 'apps', '--json'], capture_output=True, text=True, timeout=20)
        return json.loads(done.stdout) if done.returncode == 0 and done.stdout.strip() else []
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return []


def crate_add(path):
    """Put a program or a .desktop file in crate (crate-app --add, no window). Returns the crate name, or None."""
    tool = shutil.which('crate-app') or str(HOME / '.local/bin/crate-app')
    try:
        done = subprocess.run([sys.executable, '-I', tool, '--add', path], capture_output=True, text=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return done.stdout.strip() if done.returncode == 0 and done.stdout.strip() else None


CRATE_CELL_PX = {'small': 84, 'medium': 96, 'large': 116}  # one cell's width: its icon, its name (about 11 letters) and the margins, in pixels
CRATE_BURGER_PX = 40                                      # the Settings button at the end of the row


class Crates(Feed):
    """Your apps in boxes (crate), one click away, in a grid of fixed cells: the columns are what fits the widget's width.
    A cell shows whether its Internet is on, and its switch turns it on or off; a running app restarts with the new
    setting. An approved app starts in its box. An app that is not approved yet opens the crate app window."""
    name, kinds, every = 'crates', ('crates',), 20

    @staticmethod
    def names_of(boxed, chosen):
        picks = chosen.get('apps')
        hidden = set(chosen.get('hidden') or [])          # what the owner took off the widget; every other crate app shows
        if picks is None:
            return [one for one in boxed if one not in hidden]
        return [one for one in picks if one in boxed] + [one for one in boxed if one not in picks and one not in hidden]

    def value(self):
        boxed = {one['name']: one for one in crate_apps()}
        layout = self.server.layout
        shown = {}
        for widget in layout.known():
            if widget.kind not in self.kinds:
                continue
            chosen = layout.settings_of(widget)
            names_on = bool(chosen.get('names', True))
            apps = [{'id': one, 'name': boxed[one]['label'], 'css': picture_css(boxed[one]['icon'] or 'application-x-executable'),
                     'net': boxed[one]['net'] == 'on', 'next': 'off' if boxed[one]['net'] == 'on' else 'on', 'names': names_on}
                    for one in self.names_of(boxed, chosen)]          # every app: the widget scrolls to the rest
            cell = CRATE_CELL_PX.get(chosen.get('icons'), 96)
            columns = max(1, (widget.w - CRATE_BURGER_PX) // cell)     # as many cells as the width holds; the rest go below
            shown[widget.id] = [apps[at:at + columns] for at in range(0, len(apps), columns)]
        return shown

    def do(self, name, what, *rest):
        if what == 'drop':                                   # a program or .desktop file dropped on the widget (eww's ondropped gives its URI)
            path = urllib.parse.unquote(urllib.parse.urlparse(rest[0]).path) if rest and rest[0].startswith('file:') else ''
            if path:
                # in a thread: adding takes seconds, and the service must go on showing everything meanwhile
                threading.Thread(target=self.added, args=(path,), daemon=True).start()
            return
        if what == 'menu':                                   # the Settings button: the crate window, one app's menu open if named
            subprocess.run(['mesmerize-widgets', 'finish'], capture_output=True, timeout=20)   # edit mode would keep the focus
            launch('crate-app', *(['--settings', rest[0]] if rest and rest[0] in {one['name'] for one in crate_apps()} else []))
            return
        boxed = {one['name']: one for one in crate_apps()}
        if not rest or rest[0] not in boxed:
            return
        app = boxed[rest[0]]
        if what == 'start':
            if app['approved']:
                launch(CRATE, 'run', '--id', app['name'], '--', *app['command'])
            else:
                launch('crate-app')
        elif what == 'net' and len(rest) > 1 and rest[1] in ('on', 'off'):
            threading.Thread(target=self.net, args=(app, rest[1]), daemon=True).start()

    def added(self, path):
        crate_add(path)
        GLib.idle_add(self.soon)          # back in the main loop: the new app shows at once

    def net(self, app, on):
        subprocess.run([CRATE, 'set', app['name'], 'net', on], capture_output=True, timeout=20)
        if app['running'] and app['approved']:
            launch(CRATE, 'run', '--id', app['name'], '--', *app['command'])   # the running copy is replaced
        GLib.idle_add(self.soon)


class Games(Feed):
    """The Steam games played last, with their covers, from Steam's own files. Nothing is asked over the network."""
    name, kinds, every = 'games', ('games',), 60
    NOT_GAMES = re.compile(r'^(Proton|Steam Linux Runtime|Steamworks|SteamVR)')

    def value(self):
        steam = next((path for path in (DATA / 'Steam', HOME / '.steam/steam',
                                        HOME / '.var/app/com.valvesoftware.Steam/.local/share/Steam') if path.is_dir()), None)
        games = []
        if steam:
            folders = {steam} | {Path(path) for path in re.findall(r'"path"\s+"([^"]+)"', read(steam / 'steamapps/libraryfolders.vdf'))}
            seen = set()
            for folder in folders:
                for file in (folder / 'steamapps').glob('appmanifest_*.acf'):
                    said = dict(re.findall(r'"(appid|name|LastPlayed)"\s+"([^"]*)"', read(file)))
                    number = said.get('appid', '')
                    if number.isdigit() and number not in seen and not self.NOT_GAMES.match(said.get('name', '')) and int(said.get('LastPlayed') or 0):
                        seen.add(number)
                        games.append((int(said['LastPlayed']), number, said['name']))
        games.sort(reverse=True)
        return {'games': [{'id': number, 'name': line(name), 'css': self.cover(steam, number)} for _when, number, name in games[:4]]}

    @staticmethod
    def cover(steam, number):
        base = steam / 'appcache/librarycache'
        found = [base / number / 'library_600x900.jpg', base / f'{number}_library_600x900.jpg',
                 *sorted((base / number).glob('*/library_600x900.jpg')), *sorted((base / number).glob('*/library_capsule.jpg'))]
        return next((picture_css(str(path)) for path in found if path.is_file()), picture_css('applications-games-symbolic'))

    def do(self, name, what, *rest):
        if what == 'play' and rest and rest[0].isdigit():
            launch('steam', f'steam://rungameid/{rest[0]}')


# the server

def feeds():
    from .controls import Controls
    return (Settings, Clock, Calendar, Timer, Weather, Sky, System, Traffic, Drives, Music, Wallpaper, Photo, Crates, Games, Controls)


class Server:
    """Hands the feeds to eww, over a socket in this session's runtime folder that only this user can open."""

    def __init__(self, session):
        self.session, self.runtime = session, session.runtime
        os.makedirs(self.runtime, mode=0o700, exist_ok=True)
        self.layout = Layout(session.layout_path, session.catalog(), [])
        self.feeds = {feed.name: feed(self) for feed in feeds()}
        self.lines = {}         # connection: (feed's name or None, what came so far)
        self.editing = None
        self.reload()
        path = os.path.join(self.runtime, 'socket')
        if os.path.exists(path):
            os.remove(path)
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM | socket.SOCK_CLOEXEC)
        self.socket.bind(path)
        os.chmod(path, 0o600)
        self.socket.listen(64)
        GLib.io_add_watch(self.socket.fileno(), GLib.PRIORITY_DEFAULT, GLib.IO_IN, self.came)
        folder = os.path.dirname(session.layout_path)
        os.makedirs(folder, exist_ok=True)
        self.monitor = Gio.File.new_for_path(folder).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, None)
        self.monitor.connect('changed', self.file_changed)
        # crate's apps (added in its window or here): the crates widget shows a change at once, not at its next look
        crates = str(HOME / '.config' / 'mesmerize' / 'crates')
        os.makedirs(crates, exist_ok=True)
        self.crate_monitor = Gio.File.new_for_path(crates).monitor_directory(Gio.FileMonitorFlags.NONE, None)
        self.crate_monitor.connect('changed', self.crates_changed)

    def scratch(self, what, name, end=''):
        """A file in the cache for something made from `name`. The oldest go when there are many."""
        folder = Path(os.environ.get('XDG_CACHE_HOME') or HOME / '.cache') / 'mesmerize-widgets'
        folder.mkdir(mode=0o700, parents=True, exist_ok=True)
        old = sorted(folder.glob(f'{what}-*'), key=lambda path: path.stat().st_mtime)
        for path in old[:-40]:
            path.unlink(missing_ok=True)
        return folder / f'{what}-{hashlib.sha256(name.encode()).hexdigest()[:20]}{end}'

    def reload(self):
        try:
            self.layout = self.session.layout()
        except (Problem, OSError) as problem:           # the last good one stays
            print(problem, flush=True)

    def file_changed(self, _monitor, file, other, _event):
        names = {one.get_path() for one in (file, other) if one}
        if self.session.layout_path in names:
            self.refresh()

    def crates_changed(self, *_):
        if self.listeners('crates') and 'crates' in self.feeds:
            self.feeds['crates'].soon()

    def refresh(self):
        self.reload()
        for feed in self.feeds.values():
            if self.listeners(feed.name):
                feed.say()

    def listeners(self, name):
        return [line for line, (feed, _text) in self.lines.items() if feed == name]

    def came(self, *_):
        line, _ = self.socket.accept()
        line.setblocking(False)
        self.lines[line] = None, b''
        GLib.io_add_watch(line.fileno(), GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP | GLib.IO_ERR, self.heard, line)
        return GLib.SOURCE_CONTINUE

    def heard(self, _number, _condition, line):
        if line not in self.lines:
            return GLib.SOURCE_REMOVE
        try:
            text = line.recv(8192)
        except BlockingIOError:
            return GLib.SOURCE_CONTINUE
        except OSError:
            text = b''
        if not text:
            self.gone(line)
            return GLib.SOURCE_REMOVE
        feed, had = self.lines[line]
        *whole, rest = (had + text).split(b'\n')
        self.lines[line] = feed, rest[-8192:]
        for one in whole:
            words = one.decode(errors='replace').split('\t')
            if words[0] == 'sub' and len(words) == 2 and words[1] in self.feeds:
                first = not self.listeners(words[1])
                self.lines[line] = words[1], b''
                if first:
                    self.feeds[words[1]].start()
                elif self.feeds[words[1]].line:
                    self.send(words[1], self.feeds[words[1]].line, line)
                else:
                    # a feed with listeners but no line yet (its first look did not give one): make one now, so that
                    # this listener is not left waiting for a line that never comes (the "half refresh" after a reset)
                    self.feeds[words[1]].say()
            elif words[0] == 'editing':         # held open by edit mode; when it goes, however it goes, so does this
                self.editing = line
                self.session.place.say('layer', 'top')
            else:
                if words[0] == 'do' and len(words) >= 4 and words[1] in self.feeds and self.listeners(words[1]):
                    try:
                        self.feeds[words[1]].do(*words[2:])
                    except Exception as error:
                        print(f'{words[1]} {words[3]}: {type(error).__name__}: {error}', flush=True)
                self.gone(line)
                return GLib.SOURCE_REMOVE
        return GLib.SOURCE_CONTINUE

    def gone(self, line):
        feed, _ = self.lines.pop(line, (None, b''))
        line.close()
        if line is self.editing:
            self.editing = None
            self.session.place.say('layer', 'bottom')
        if feed and not self.listeners(feed):
            self.feeds[feed].end()

    def close(self):
        """The end of the session, or of this service: nothing we started stays."""
        for feed in self.feeds.values():
            if self.listeners(feed.name):
                feed.end()
        self.socket.close()

    def send(self, name, text, only=None):
        for line in [only] if only else self.listeners(name):
            try:
                line.setblocking(True)
                line.settimeout(1)
                line.sendall(text.encode() + b'\n')
                line.setblocking(False)
            except OSError:
                self.gone(line)
