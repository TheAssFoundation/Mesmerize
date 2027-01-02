#!/usr/bin/python3 -I
"""stand-in.py LOG [one|none] : says on the session bus what Mesmer Mode would say, with four games, and notes in LOG what it is told.
"one": a processor with one kind of core; "none": no game was ever played."""
import json, sys
from gi.repository import Gio, GLib
log, kind = sys.argv[1], sys.argv[2:]
games = {} if 'none' in kind else {
    'steam:1903340': {'name': 'Clair Obscur: Expedition 33', 'windows': ['sandfall-win64-shipping.exe', 'steam_app_1903340']},
    'steam:1794680': {'name': 'Vampire Survivors', 'windows': ['steam_app_1794680', 'vampiresurvivors.exe']},
    'steam:3017860': {'name': 'DOOM: The Dark Ages', 'windows': ['doomthedarkages.exe', 'steam_app_3017860']},
    'supertuxkart': {'name': 'supertuxkart', 'windows': ['supertuxkart']}}
two = 'one' not in kind
state = {'cache': '0-7,16-23' if two else None, 'fast': '8-15,24-31' if two else None, 'why': '', 'limited': bool(games), 'known': games,
         'games': [['mesmer-game-x-1.scope', 'SandFall-Win64-Shipping.exe', True]] if games else [], 'settings': {'on': True, 'cores': {'steam:1794680': 'fast'} if two and games else {}}}
xml = '''<node><interface name="net.mesmerize.MesmerMode1"><method name="Status"><arg type="s" direction="out"/></method>
<method name="Switch"><arg type="b" direction="in"/></method>
<method name="Choose"><arg type="s" direction="in"/><arg type="s" direction="in"/></method></interface></node>'''
def call(bus, sender, path, interface, method, arguments, answer):
    arguments = arguments.unpack()
    if method == 'Status': return answer.return_value(GLib.Variant('(s)', (json.dumps(state),)))
    with open(log, 'a') as file: print(method, *arguments, file=file)
    if method == 'Switch': state['settings']['on'] = arguments[0]
    elif arguments[1] == 'automatic': state['settings']['cores'].pop(arguments[0], None)
    else: state['settings']['cores'][arguments[0]] = arguments[1]
    answer.return_value(None)
def ready(bus, name): bus.register_object('/net/mesmerize/MesmerMode1', Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0], call, None, None)
Gio.bus_own_name(Gio.BusType.SESSION, 'net.mesmerize.MesmerMode1', 0, ready, None, None)
GLib.MainLoop().run()
