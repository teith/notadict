#!/bin/bash
# What a reader has to wait for with 142 dictionaries: some of those that auf has bought, picked by chance. Their files as the app
# makes them now and with the texts themselves, then the webs with the threads and the memory of a phone. Everything stays on the
# Mac, only numbers are printed. phone.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
models=$W/in/$1
out=$W/$2
mkdir -p $out
# Once prepared they stay for the next models.
if [ ! -d $out/cache-2 ]; then
  python3 $R/sample.py $W/dump-own $W/own $out/own 142 7 > $out/dicts.txt || exit 1
  for mode in 0 2; do /usr/bin/time -l $S prepare $out/own $out/cache-$mode --mode=$mode > $out/prepare-$mode.txt 2>&1; done
fi
echo "$(wc -l < $out/dicts.txt) dictionaries, $(du -shL $out/own | cut -f1)"
for mode in 0 2; do
  echo "== prepared, mode $mode"
  grep -E "^in all|maximum resident| real" $out/prepare-$mode.txt
done
for how in "10 1" "4 1" "4 4" "4 16"; do
  set -- $how
  /usr/bin/time -l $S web $out/own $out/cache-0 $out/dicts.txt $out --langs=deu,eng,fra,spa,ita,rus,pol,nld,swe,por,lat,ell,ces,tur,hun,fin --models=$models --threads=$1 --knobs=parts:$2 > $out/web-$1-$2.txt 2>&1
  echo "== webs, threads $1, parts $2"
  grep -E "are missing|first round|a file of|maximum resident| real" $out/web-$1-$2.txt
done
du -sh $out/cache-0 $out/cache-2
