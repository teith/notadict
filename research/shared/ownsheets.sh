#!/bin/bash
# What the trees learn from, out of the dictionaries that auf has bought: all of them and smaller collections. All of it stays on the Mac.
# ownsheets.sh <name> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
name=$1; shift
langs=${LANGS:-deu,fra,pol,fin,eng,spa,nld}
mkdir -p $W/own-$name
python3 $R/owndicts.py $W/dump-own > $W/own-$name/dicts.txt
for part in ${PARTS:-all 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2}; do
  out=$W/own-$name/$part
  mkdir -p $out
  case $part in
    all) cp $W/own-$name/dicts.txt $out/dicts.txt ;;
    *) awk -v s=${part#*-} -v q=${part%-*} 'BEGIN { srand(s) } rand() < q' $W/own-$name/dicts.txt > $out/dicts.txt ;;
  esac
  $S web $W/own $W/cache-own/all $out/dicts.txt $out --langs=$langs --asked=$W/in/words-fold.tsv "$@" > $out/log.txt 2>&1
  rm -f $out/*.web
  echo "$part $(date +%T): $(wc -l < $out/dicts.txt) dictionaries, $(cat $out/???.tsv $out/*.top.tsv 2>/dev/null | wc -l) lines, $(tail -2 $out/log.txt | head -1 | cut -c1-60)"
done
