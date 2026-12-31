"""The watch's socket: a widget's feed that subscribes must get a line, even when it is not the first to ask for that feed.

Regression for the "half refresh" after a widget reset: a feed with a listener but no line yet left the new listener
waiting for ever (eww's deflisten stays empty, so the widget shows zeros or nothing until something changes).
These drive the real Server.heard with fake connections, so no socket is needed.
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import feeds


class Conn:
    """A stand-in for one connected feed process: its request bytes come in, what the server sends back is kept."""

    def __init__(self, request=b''):
        self.incoming, self.sent = request, []

    def setblocking(self, _on):
        pass

    def settimeout(self, _seconds):
        pass

    def recv(self, _size):
        data, self.incoming = self.incoming, b''
        return data

    def sendall(self, data):
        self.sent.append(data)

    def close(self):
        pass


class Quiet(feeds.Feed):
    name = 'quiet'

    def value(self):
        return {'n': 1}


def server_with_feed():
    server = object.__new__(feeds.Server)
    server.lines, server.editing = {}, None
    server.feeds = {'quiet': Quiet(server)}
    return server


def subscribe(server, conn):
    """What the main loop does when a feed's request arrives on a connection."""
    server.lines[conn] = None, b''
    return server.heard(0, 0, conn)


class RealHeard(unittest.TestCase):
    def test_the_first_listener_gets_the_line(self):
        server, conn = server_with_feed(), Conn(b'sub\tquiet\n')
        self.assertEqual(subscribe(server, conn), feeds.GLib.SOURCE_CONTINUE)
        self.assertEqual(conn.sent, [b'{"n": 1}\n'])

    def test_a_later_listener_gets_the_line_when_the_feed_has_one(self):
        server, first, later = server_with_feed(), Conn(b'sub\tquiet\n'), Conn(b'sub\tquiet\n')
        subscribe(server, first)
        subscribe(server, later)
        self.assertEqual(later.sent, [b'{"n": 1}\n'])

    def test_a_later_listener_gets_a_line_when_the_feed_has_none_yet(self):
        # the state that left a widget empty after a reset: a listener is there, the feed has no line
        server, first, later = server_with_feed(), Conn(b'sub\tquiet\n'), Conn(b'sub\tquiet\n')
        subscribe(server, first)
        server.feeds['quiet'].line = None
        subscribe(server, later)
        self.assertEqual(later.sent, [b'{"n": 1}\n'])


if __name__ == '__main__':
    unittest.main()
