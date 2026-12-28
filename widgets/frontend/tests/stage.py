#!/usr/bin/env python3
"""Pretend services for a test desktop: a music player and Flux on the session bus, a weather service on 127.0.0.1, a
Steam library and wpctl. Prints the settings for the shell to take over, then stays. Usage: stage.py FOLDER"""
import http.server
import json
import os
import sys
import threading
import time
from pathlib import Path

import cairo
import gi

gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib  # noqa: E402

folder = Path(sys.argv[1])
folder.mkdir(parents=True, exist_ok=True)
LONG = bool(os.environ.get('LONG'))      # the longest words that may come
WALL = {'W': 'W' * 300, 'cjk': '東京都特許許可局長今日急遽休暇許可拒否' * 15, 'emoji': '👨‍👩‍👧‍👦🏳️‍🌈🔥🎮' * 40, 'arabic': 'الموسيقى العربية الطويلة جدا ' * 12, 'zalgo': 'Z̸̢̛͖͎͔̗̓̈́͌a̷̡̛̦̻͇͒̓̕l̴̨̛̗̖̀̈́͝g̶̢̧̛̟͗̏͠o̵̢̡̳̓̓̚' * 30}.get(os.environ.get('LONG'))     # one endless name


def picture(path, colours, text, width=600, height=900):
    surface = cairo.ImageSurface(cairo.FORMAT_RGB24, width, height)
    context = cairo.Context(surface)
    fill = cairo.LinearGradient(0, 0, width, height)
    for stop, colour in enumerate(colours):
        fill.add_color_stop_rgb(stop, *colour)
    context.set_source(fill)
    context.paint()
    context.set_source_rgb(1, 1, 1)
    context.set_font_size(width / 6)
    context.move_to(width / 10, height / 2)
    context.show_text(text)
    path.parent.mkdir(parents=True, exist_ok=True)
    surface.write_to_png(str(path))


picture(folder / 'cover.png', [(.9, .3, .5), (.2, .1, .5)], 'Album', 600, 600)
for number, colours in enumerate([[(.1, .5, .6), (.9, .8, .5)], [(.5, .2, .6), (.95, .5, .3)]]):
    picture(folder / f'pictures/picture-{number}.png', colours, f'Picture {number + 1}', 1200, 800)
steam = Path(os.environ['HOME']) / '.local/share/Steam'
(steam / 'steamapps').mkdir(parents=True, exist_ok=True)
for number, (name, colours) in enumerate({(WALL if WALL else 'The Extraordinarily Long Survivors: Definitive Edition' if LONG else 'Test Survivors'): [(.6, .1, .2), (.1, .1, .3)], 'Hollow Test': [(.1, .3, .5), (.7, .8, .9)],
                                          'Test Valley': [(.2, .6, .2), (.9, .9, .4)], 'Half Test 2': [(.9, .5, .1), (.3, .2, .1)],
                                          'Proton 10': [(0, 0, 0), (1, 1, 1)]}.items()):
    (steam / f'steamapps/appmanifest_{100 + number}.acf').write_text(
        f'"AppState"\n{{\n\t"appid"\t\t"{100 + number}"\n\t"name"\t\t"{name}"\n\t"LastPlayed"\t\t"{int(time.time()) - 1000 * number}"\n}}\n')
    picture(steam / f'appcache/librarycache/{100 + number}/library_600x900.jpg', colours, name)
tools = folder / 'bin'
tools.mkdir(exist_ok=True)
SPEAKERS = WALL if WALL else 'Navi 48 HDMI/DP Audio Controller Digital Stereo (HDMI 3) [Beyond TV]' if LONG else 'Test speakers'
(folder / 'sinks').write_text(json.dumps([{'name': 'test.speakers', 'description': SPEAKERS}, {'name': 'test.headphones', 'description': 'Test headphones'}]))
for name, text in {'wpctl': 'case $1 in get-volume) echo "Volume: ${VOLUME:-0.42}";; inspect) if [ -e "$STAGE/headphones" ]; then echo "  * node.description = \\"Test headphones\\""; echo "  * node.name = \\"test.headphones\\""; else echo "  * node.description = \\"{SPEAKERS}\\""; echo "  * node.name = \\"test.speakers\\""; fi;; *) echo "$@" >> "$STAGE/did";; esac',
                   'pactl': '[ "$1" = subscribe ] && exec sleep 1000; cat "$STAGE/sinks"', 'systemctl': 'echo "systemctl $@" >> "$STAGE/did"; echo active',
                   'notify-send': 'echo "notify-send $@" >> "$STAGE/did"', 'steam': 'echo "steam $@" >> "$STAGE/did"',
                   'cosmic-settings': 'echo "cosmic-settings $@" >> "$STAGE/did"', 'cosmic-hdr': 'echo "cosmic-hdr $@" >> "$STAGE/did"'}.items():
    (tools / name).write_text('#!/bin/bash\n' + text.replace('{SPEAKERS}', SPEAKERS) + '\n')
    (tools / name).chmod(0o755)


class Weather(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        days = [time.strftime('%Y-%m-%d', time.localtime(time.time() + 86400 * day)) for day in range(5)]
        if 'search' in self.path:
            text = json.dumps({'results': [{'name': 'Testville', 'admin1': 'Testland', 'country': 'Nowhere', 'latitude': 40.0, 'longitude': -75.0}]})
        else:
            text = json.dumps({'current': {'temperature_2m': -40 if LONG else 21.4, 'apparent_temperature': -44 if LONG else 20.1,
                                           'relative_humidity_2m': 100 if LONG else 48, 'weather_code': 96 if LONG else 2,
                                           'is_day': 1, 'wind_speed_10m': 180 if LONG else 11},
                               'daily': {'time': days, 'weather_code': [2, 0, 61, 95, 73], 'temperature_2m_max': [-22, -24, -18, -17, -12] if LONG else [22, 24, 18, 17, 2],
                                         'temperature_2m_min': [-32, -33, -31, -39, -33] if LONG else [12, 13, 11, 9, -3]}})
        self.send_response(200)
        self.end_headers()
        self.wfile.write(text.encode())

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Weather)
threading.Thread(target=server.serve_forever, daemon=True).start()

did = open(folder / 'did', 'a', buffering=1)
state = {'player': {'PlaybackStatus': GLib.Variant('s', 'Playing'), 'Position': GLib.Variant('x', 36_083_000_000 if LONG else 83_000_000), 'Metadata': GLib.Variant('a{sv}', {
    'xesam:title': GLib.Variant('s', WALL if WALL else 'A song whose name goes on and on (Extended Donaudampfschifffahrtsgesellschaft Remix)' if LONG else 'A song for the test bench'), 'xesam:artist': GLib.Variant('as', [WALL] if WALL else ['Llanfairpwllgwyngyllgogerychwyrndrobwllllantysiliogogogoch feat. Everyone'] if LONG else ['The Headless Displays']),
    'mpris:length': GLib.Variant('x', 36_214_000_000 if LONG else 214_000_000), 'mpris:trackid': GLib.Variant('o', '/one'),
    'mpris:artUrl': GLib.Variant('s', f'file://{folder}/cover.png')})},
    'flux': {'Playing': GLib.Variant('b', True), 'Source': GLib.Variant('s', '/videos/' + (WALL[:60] if WALL else 'Donaudampfschifffahrtsgesellschaft in the rain, 4K, ten hours' if LONG else 'Mesmerize Aurora') + '.mp4')}}
FACES = {'player': ('org.mpris.MediaPlayer2.stage', '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player',
                    '<method name="PlayPause"/><method name="Next"/><method name="Previous"/><property name="PlaybackStatus" type="s" access="read"/>'
                    '<property name="Position" type="x" access="read"/><property name="Metadata" type="a{sv}" access="read"/>'),
         'flux': ('io.github.franz_net.CosmicExtFlux1', '/io/github/franz_net/CosmicExtFlux', 'io.github.franz_net.CosmicExtFlux1',
                  '<method name="Play"/><method name="Pause"/><property name="Playing" type="b" access="read"/><property name="Source" type="s" access="read"/>')}
bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def serve(which):
    name, path, face, inside = FACES[which]

    def call(_bus, _sender, _path, _face, method, _arguments, answer):
        did.write(f'{which} {method}\n')
        if which == 'flux':
            key, value = 'Playing', GLib.Variant('b', method == 'Play')
        else:
            key, value = 'PlaybackStatus', GLib.Variant('s', 'Paused' if method == 'PlayPause' and state[which]['PlaybackStatus'].unpack() == 'Playing' else 'Playing')
        state[which][key] = value
        bus.emit_signal(None, path, 'org.freedesktop.DBus.Properties', 'PropertiesChanged', GLib.Variant('(sa{sv}as)', (face, {key: value}, [])))
        answer.return_value(None)
    info = Gio.DBusNodeInfo.new_for_xml(f'<node><interface name="{face}">{inside}</interface></node>')
    bus.register_object(path, info.interfaces[0], call, lambda _b, _s, _p, _f, key: state[which][key], None)
    Gio.bus_own_name_on_connection(bus, name, Gio.BusNameOwnerFlags.NONE, None, None)


serve('player')
serve('flux')
(folder / 'env').write_text(f'export STAGE={folder} PATH={tools}:$PATH MESMERIZE_WIDGETS_TEST=1 MESMERIZE_WEATHER_URL=http://127.0.0.1:{server.server_port}/ '
                            f'MESMERIZE_PLACES_URL=http://127.0.0.1:{server.server_port}/search\n')
GLib.MainLoop().run()
