#!/bin/sh
# The installed driver in a throwaway guest: Canon's program alone aborts at the end of every job; started through the
# wrapper it does not, and what it sends to the printer is the same. Nothing is printed: the "printer" is a file.
# Run: scripts/guest-run.sh packaging/mesmerize-canon-lbp/guest-test.sh OUTDIR ; the last lines say PASS or FAIL.
B=/bin/busybox
$B mount -t proc p /proc; $B mount -t sysfs s /sys; $B mount -t devtmpfs d /dev
$B mkdir -p /dev/shm /dev/pts; $B mount -t tmpfs t /dev/shm; $B mount -t devpts x /dev/pts
$B mount -t tmpfs t /run; $B mount -t tmpfs t /tmp
$B mkdir -p /lower /run/up /run/wk
$B mount -t virtiofs -o ro usr /lower || $B poweroff -f
$B ln -s lower/lib /lib; $B ln -s lower/lib /lib64; LD_LIBRARY_PATH=/lower/lib /lower/bin/modprobe overlay; $B rm /lib /lib64
$B mount -t overlay -o lowerdir=/lower,upperdir=/run/up,workdir=/run/wk o /usr || { echo NO OVERLAY; $B poweroff -f; }
$B ln -s usr/lib /lib; $B ln -s usr/lib /lib64
export PATH=/usr/bin:/bin HOME=/root LANG=C
mkdir -p /var/cache/Canon/CUPS_SFPR/LBP6030 /etc/cups/ppd /etc/fonts
echo "<fontconfig><dir>/usr/share/fonts</dir><cachedir>/tmp/fontcache</cachedir></fontconfig>" > /etc/fonts/fonts.conf
chmod 1777 /tmp; chown -R lp:lp /var/cache/Canon
echo '/tmp/core.%e.%p' > /proc/sys/kernel/core_pattern
ulimit -c unlimited
export PRINTER=LBP6030 PPD=/etc/cups/ppd/LBP6030.ppd DEVICE_URI=file:/tmp/fake.prn
ln -s /usr/share/cups/model/CNRCUPSLBP6030ZNK.ppd "$PPD"
cd /tmp
gs -q -dSAFER -dBATCH -dNOPAUSE -sDEVICE=cups -sOutputFile=one.ras -r600 -dcupsColorSpace=1 -dcupsBitsPerColor=8 -sPAPERSIZE=a4 -c "100 100 moveto 200 200 lineto stroke showpage" 2>/dev/null
cp /usr/share/cups/data/default-testpage.pdf testpage.pdf
gs -q -dSAFER -dBATCH -dNOPAUSE -sDEVICE=pdfwrite -sOutputFile=three.pdf -sPAPERSIZE=a4 -c "/Helvetica findfont 40 scalefont setfont 72 700 moveto (Mesmerize page one) show showpage 72 400 moveto (page two) show 0 0 moveto 500 800 lineto stroke showpage 100 100 300 300 rectfill showpage" 2>/dev/null
bad=0
jobs() { # $1 label, $2 aborts expected per job
  for copies in 1 2; do
    n=$1-direct-$copies
    timeout 40 /usr/lib/cups/filter/rastertosfp 7 lp Synthetic $copies "PageSize=A4" <one.ras >$n.prn 2>$n.err
    a=$(grep -aci 'double free\|corruption' $n.err); c=$(ls /tmp/core.* 2>/dev/null | wc -l); rm -f /tmp/core.*
    echo "$n: $(wc -c <$n.prn) bytes, aborts $a, core dumps $c, guard lines $(grep -ac 'free-guard' $n.err)"
    [ "$a" = "$2" ] && [ "$c" = "$2" ] || { echo "  expected $2 abort(s)"; bad=1; }
  done
  for d in testpage three; do # the whole filter chain, as the print service runs it
    n=$1-chain-$d
    timeout 60 cupsfilter -p "$PPD" -m printer/foo -i application/pdf -n 1 -o PageSize=A4 $d.pdf >$n.prn 2>$n.err
    echo "$n: $(wc -c <$n.prn) bytes, core dumps $(ls /tmp/core.* 2>/dev/null | wc -l)"; rm -f /tmp/core.*
  done
}
grep -q free-guard /usr/bin/cnrsdrvsfp || { echo "FAIL: /usr/bin/cnrsdrvsfp is not the wrapper (package older than 5.10-3?)"; echo 'END TEST'; $B poweroff -f; }
cp /usr/bin/cnrsdrvsfp /tmp/wrapper
echo "== Canon's program alone"
cp /usr/lib/Canon/CUPS_SFPR/cnrsdrvsfp /usr/bin/cnrsdrvsfp; jobs alone 1
echo "== through the wrapper, as installed"
cp /tmp/wrapper /usr/bin/cnrsdrvsfp; jobs guarded 0
for n in direct-1 direct-2 chain-testpage chain-three; do
  d=$(cmp -l alone-$n.prn guarded-$n.prn | wc -l) # the driver writes the time of day into two bytes of its header
  echo "$n: $d byte(s) differ of $(wc -c <guarded-$n.prn)"; [ "$d" -le 2 ] && [ -s guarded-$n.prn ] || bad=1
done
[ $bad = 0 ] && echo "PASS: no abort with the guard, output unchanged" || echo "FAIL"
echo 'END TEST'; $B poweroff -f
