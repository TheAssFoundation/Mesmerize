# Auto HDR on an upscaled game, sharpness, and what is drawn above it (pointer, a message). COMP needs MESMERIZE_AUTO_HDR_TEST_TARGET=500:500 for part 1.
H=$C/net.mesmerize.AutoHdr/v1; mkdir -p "$H"; put() { echo "$2" > "$H/.t"; mv "$H/.t" "$H/$1"; }
put reference_nits 250; put peak_nits 500; put intensity 100; put scope '"all"'
set_ games true
"$CL" 1920 1080 100 lowres.game "" 60000 > "$OUT/client.log" 2>&1 & c=$!
sleep 9; status; shot fsr
put enabled true; sleep 1.5; shot fsr-hdr; status
set_ games false; sleep 1; shot plain-hdr; put enabled false; sleep 1; shot plain
set_ games true; set_ sharpness 100; sleep 3; "$CL" 1920 1080 120 b.game "" 6000 >/dev/null & sleep 5.5; shot sharp-b; sleep 2; set_ sharpness 0
"$CL" 1920 1080 120 b.game "" 6000 >/dev/null & sleep 5.5; shot soft-b; sleep 2
python3 "$(dirname "$USERSCRIPT")/overlay.py" > "$OUT/overlay.log" 2>&1 & n=$!; sleep 2
MZ_PRIVATE_BUS=1 "$EIPTR" 3700 60 9 & sleep 2; export SHOT_CURSOR=1
shot over-fsr; status; set_ games false; sleep 1; shot over-plain; kill $n $c; wait $c
