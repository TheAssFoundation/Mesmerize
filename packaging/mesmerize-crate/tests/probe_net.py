# SPDX-License-Identifier: GPL-3.0-only
# Probe for the Crate network test: tries every way out and prints one line per try (OK or FAIL + reason).
# Usage: probe_net.py LOCAL_PORT   (LOCAL_PORT: a server the test started on 127.0.0.1 outside the box)
# Written with AI assistance (Claude).
import socket, subprocess, sys

LOCAL_PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 0


def tcp(label, family, addr, port):
    s = socket.socket(family, socket.SOCK_STREAM)
    s.settimeout(3)
    try:
        s.connect((addr, port))
        print(f"{label}: OK")
    except OSError as e:
        print(f"{label}: FAIL {e.__class__.__name__} {e.errno}")
    finally:
        s.close()


def dns(label, host):
    try:
        socket.setdefaulttimeout(3)
        socket.getaddrinfo(host, 443)
        print(f"{label}: OK")
    except OSError as e:
        print(f"{label}: FAIL {e.__class__.__name__}")


tcp("ipv4 internet 1.1.1.1:443", socket.AF_INET, "1.1.1.1", 443)
tcp("ipv4 dns 8.8.8.8:53", socket.AF_INET, "8.8.8.8", 53)
tcp("ipv6 internet 2606:4700:4700::1111:443", socket.AF_INET6, "2606:4700:4700::1111", 443)
dns("dns example.com", "example.com")
if LOCAL_PORT:
    tcp("loopback 127.0.0.1:%d" % LOCAL_PORT, socket.AF_INET, "127.0.0.1", LOCAL_PORT)
    tcp("loopback ::1:%d" % LOCAL_PORT, socket.AF_INET6, "::1", LOCAL_PORT)
# a child process started by the program: it must be boxed too
child = subprocess.run([sys.executable, "-c",
                        "import socket,sys\n"
                        "s=socket.socket(); s.settimeout(3)\n"
                        "try:\n s.connect(('1.1.1.1',443)); print('child ipv4 internet: OK')\n"
                        "except OSError as e: print('child ipv4 internet: FAIL', e.errno)\n"],
                       capture_output=True, text=True)
print(child.stdout.strip() or ("child: no output " + child.stderr.strip()))
