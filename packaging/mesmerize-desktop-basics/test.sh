#!/bin/bash
# Tests of mesmerize-desktop-basics; no root, nothing of the real system is changed.
# The firewall is tried between two "computers" in a private network namespace.
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || [ ! -x "${0%/*}/../../scripts/step" ] || MESMERIZE_ALIVE=1 exec "${0%/*}/../../scripts/step" --verbose "Testing the desktop basics" -- bash "$0" "$@"
here=$(cd "$(dirname "$0")" && pwd)
if [ "${1:-}" = inside ]; then
  t=$2
  ip link set lo up
  unshare -n sleep 60 & peer=$!
  for _ in $(seq 50); do [ "$(readlink /proc/$peer/ns/net)" != "$(readlink /proc/self/ns/net)" ] && break; sleep 0.05; done
  ip link add here0 type veth peer name peer0 netns "$peer"
  # home addresses, and addresses that stand for the internet
  ip addr add 192.168.77.1/24 dev here0; ip addr add 203.0.113.1/24 dev here0; ip link set here0 up
  P=(nsenter -t "$peer" -n)
  "${P[@]}" ip link set lo up
  "${P[@]}" ip addr add 192.168.77.2/24 dev peer0; "${P[@]}" ip addr add 203.0.113.2/24 dev peer0; "${P[@]}" ip link set peer0 up
  cat > "$t/net.py" <<'PY'
import socket, sys, threading, time
def serve(ports):
    for p in ports:
        s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.bind(("", p)); s.listen()
        threading.Thread(target=lambda s=s: [s.accept()[0].close() for _ in iter(int, 1)], daemon=True).start()
    u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); u.bind(("", 27031))
    def echo():
        while True: d, a = u.recvfrom(99); u.sendto(d, a)
    threading.Thread(target=echo, daemon=True).start()
    time.sleep(50)
def idle(src, dst, port):
    kind = socket.SOCK_STREAM if port == 27037 else socket.SOCK_DGRAM
    with socket.socket(socket.AF_INET, kind) as s:
        s.bind((src, 0)); s.settimeout(1)
        try:
            s.connect((dst, port))
            if kind == socket.SOCK_DGRAM: s.send(b'x'); s.recv(1)
        except TimeoutError: return 'dropped'
        except ConnectionRefusedError: return 'refused'
        return 'unexpected reply'
def tcp(src, dst, port):
    try: socket.create_connection((dst, port), 1, (src, 0)).close(); return "open"
    except OSError: return "blocked"
def udp(src, dst, port):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind((src, 0)); s.settimeout(1); s.sendto(b"x", (dst, port))
    try: s.recv(9); return "open"
    except OSError: return "blocked"
if sys.argv[1] == "serve": serve([int(p) for p in sys.argv[2:]])
else: print(globals()[sys.argv[1]](sys.argv[2], sys.argv[3], int(sys.argv[4])))
PY
  python3 "$t/net.py" serve 22 631 8080 27036 & s1=$!
  "${P[@]}" python3 "$t/net.py" serve 443 & s2=$!
  trap 'kill $s1 $s2 $peer 2>/dev/null || true' EXIT
  sleep 1
  want() { local got; got=$("${@:3}"); printf '%-60s %s\n' "$2" "$got"; [ "$got" = "$1" ] || { echo "FAIL: $2: expected $1"; exit 1; }; }
  peer() { "${P[@]}" python3 "$t/net.py" "$@"; }
  echo "without the firewall (shows that the test can connect)"
  for p in 22 631 8080 27036; do want open "home -> this computer, tcp $p" peer tcp 192.168.77.2 192.168.77.1 $p; done
  want open "internet -> this computer, tcp 27036" peer tcp 203.0.113.2 203.0.113.1 27036
  for p in 27037 27032; do want refused "no firewall, unused $p" peer idle 192.168.77.2 192.168.77.1 $p; done
  nft -f "$t/firewall.nft"; nft -f "$t/firewall.nft" # a second load must work too
  echo "with it"
  for p in 27037 27032; do want dropped "unused Steam port $p" peer idle 192.168.77.2 192.168.77.1 $p; done
  python3 -c 'import socket,signal; signal.alarm(7); t=socket.socket(); t.bind(("192.168.77.1",27037)); t.listen(); u=socket.socket(type=socket.SOCK_DGRAM); u.bind(("192.168.77.1",27032)); u.settimeout(5); c,_=t.accept(); c.close(); d,a=u.recvfrom(99); u.sendto(d,a)' & specific=$!
  sleep 0.2
  want open "specific TCP listener" peer tcp 192.168.77.2 192.168.77.1 27037
  want open "specific UDP listener" peer udp 192.168.77.2 192.168.77.1 27032
  wait "$specific"
  for p in 27037 27032; do want dropped "stopped Steam port $p" peer idle 192.168.77.2 192.168.77.1 $p; done
  for p in 22 631 8080; do want blocked "home -> this computer, tcp $p" peer tcp 192.168.77.2 192.168.77.1 $p; done
  want open "home -> Steam, tcp 27036" peer tcp 192.168.77.2 192.168.77.1 27036
  want open "home -> Steam, udp 27031" peer udp 192.168.77.2 192.168.77.1 27031
  want blocked "internet -> Steam, tcp 27036" peer tcp 203.0.113.2 203.0.113.1 27036
  want blocked "internet -> Steam, udp 27031" peer udp 203.0.113.2 203.0.113.1 27031
  want open "this computer -> internet, tcp 443" python3 "$t/net.py" tcp 203.0.113.1 203.0.113.2 443
  want open "this computer -> itself, tcp 631" python3 "$t/net.py" tcp 127.0.0.1 127.0.0.1 631
  "${P[@]}" ping -c1 -W1 192.168.77.1 > /dev/null && echo "ping answers"
  sed -i 's/^#\(tcp dport 22 \)/\1/' "$t/services.nft"; nft -f "$t/firewall.nft"
  want open "after allowing SSH in the services file, tcp 22" peer tcp 192.168.77.2 192.168.77.1 22
  nft destroy table inet mesmerize
  want open "after stopping the firewall, tcp 8080" peer tcp 192.168.77.2 192.168.77.1 8080
  exit 0
fi
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp "$here/firewall-services.nft" "$t/services.nft"
sed "s#/etc/mesmerize/firewall-services.nft#$t/services.nft#" "$here/firewall.nft" > "$t/firewall.nft"
unshare -Urn bash "$here/test.sh" inside "$t"

echo "firmware notice"
mkdir -p "$t/lib" "$t/state"; install -m755 "$here/firmware-notice" "$t/lib/"
printf '#!/bin/sh\nprintf "%%s|" "$@" >> "%s/shown"\n' "$t" > "$t/lib/notify-users"
printf '#!/bin/sh\ncat "%s/answer"\n' "$t" > "$t/fwupdmgr"; chmod +x "$t/lib/notify-users" "$t/fwupdmgr"
look() { STATE_DIRECTORY="$t/state" FWUPDMGR="$t/fwupdmgr" python3 -I "$t/lib/firmware-notice"; }
echo '{"Devices":[]}' > "$t/answer"; look; [ ! -e "$t/shown" ]
echo '{"Devices":[{"Name":"SSD","Releases":[{"Version":"2.0"}]}]}' > "$t/answer"; look; grep -q "SSD 2.0" "$t/shown"
rm "$t/shown"; look; [ ! -e "$t/shown" ]     # the same update is not announced twice
echo 'broken' > "$t/answer"; ! look

echo "disk warning"
cp "$here/disk-warning" "$t/lib/"
SMARTD_DEVICE=/dev/nvme9 SMARTD_MESSAGE="media errors went up" sh "$t/lib/disk-warning"
grep -q "critical|drive-harddisk|Disk problem: /dev/nvme9|media errors went up" "$t/shown"

echo "units"
sed "s#/usr/lib/mesmerize/#$t/lib/#" "$here/mesmerize-firmware-notice.service" > "$t/mesmerize-firmware-notice.service"
cp "$here"/mesmerize-firewall.service "$here"/mesmerize-firmware-notice.timer "$t/"
systemd-analyze verify --recursive-errors=no "$t"/mesmerize-*.{service,timer}
systemd-analyze verify --user --recursive-errors=no "$here/mesmerize-wallet-login.service"
echo "all passed"
