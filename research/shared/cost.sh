#!/bin/bash
# Webs that are taught by webs, and what a web costs with fewer threads and in parts. cost.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
LANGS=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur,rus,ita,swe,ell,por,ara PARTS="all small" bash $W/src/research/shared/sheets.sh anew-2 $2-two --models=$W/in/$1 --rounds=2
mkdir -p $W/$2-cost
for how in "10 1" "4 1" "1 1" "4 4" "4 16"; do
  set -- "$1" "$2" $how
  /usr/bin/time -l $S web $W/free $W/anew-2 $W/in/dicts.tsv $W/$2-cost --langs=deu,eng --models=$W/in/$1 --threads=$3 --knobs=parts:$4 > $W/$2-cost/log-$3-$4.txt 2>&1
  echo "== threads $3, parts $4"
  grep -E "first round|a file of|real|maximum resident" $W/$2-cost/log-$3-$4.txt
done
