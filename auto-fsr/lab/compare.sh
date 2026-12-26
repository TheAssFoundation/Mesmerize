#!/bin/bash
# compare.sh OUT [fsrlab options]: all methods, a few per process (AMD's library limits contexts)
W=$(dirname "$(readlink -f "$0")"); D=~/Documents/fsr4-unreal-linux/Plugins/FSR/Binaries/ThirdParty/Linux; O=$1; shift
for g in ${ONLY:-bilinear,catmull,fsr4-engine,fsr3-engine fsr4-nojitter,fsr4-jitterflow,fsr3-jitterflow,fsr4-flow fsr3-flow,fsr4-single,bilinear-aa,catmull-aa fsr4-flow-aa,fsr3-flow-aa,fsr4-single-aa}; do
 $W/lab/fsrlab dll=$D spv=$W/lab out=$O only=$g "$@" 2>&1 | grep -vE 'conformant'; done | awk '/^method/{if(h++)next}/RADV|reconstructed/{if(s[$0]++)next}1'
