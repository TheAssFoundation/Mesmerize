#!/bin/bash
# sheet.sh DIR W:H:X:Y OUT NAME...: cut the window out of each picture and put them on one sheet, three in a row
d=$1 c=$2 o=$3; shift 3; w=${c%%:*}; h=$(cut -d: -f2 <<< $c); i=(); f=; l=; n=0
for s; do i+=(-i "$d/$s.png"); f+="[$n]crop=$c[c$n];"; l+="${l:+|}$((n%3*w))_$((n/3*h))"; n=$((n+1)); done
for ((k=0;k<n;k++)); do f+="[c$k]"; done
ffmpeg -nostdin -loglevel error -y "${i[@]}" -filter_complex "${f}xstack=inputs=$n:layout=$l:fill=black" "$o"
