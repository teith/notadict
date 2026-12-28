#!/bin/bash
# What the trees learn from, for all free dictionaries and for smaller collections of them, or the lists if there are models.
# sheets.sh <cache> <name> [more options of `shared web`]          (WHY=all: also why the words are in the lists, for that part)
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
cache=$1; name=$2; shift 2
langs=${LANGS:-deu,fra,pol,fin,eng,spa,nld}
mkdir -p $W/$name
for part in ${PARTS:-all 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2 0.06-1 0.06-2}; do
  out=$W/$name/$part
  mkdir -p $out
  case $part in
    all) cp $W/in/dicts.tsv $out/dicts.txt ;;
    small) cp $W/in/small.tsv $out/dicts.txt ;;
    *) awk -v s=${part#*-} -v q=${part%-*} 'BEGIN { srand(s) } rand() < q' $W/in/dicts.tsv > $out/dicts.txt ;;
  esac
  $S web $W/free $W/$cache $out/dicts.txt $out --langs=$langs --asked=$W/in/words-fold.tsv $([ "${WHY:-}" = $part ] && echo --why) "$@" > $out/log.txt 2>&1
  echo "$part: $(wc -l < $out/dicts.txt) dictionaries, $(cat $out/*.tsv 2>/dev/null | wc -l) lines, $(grep -E 'first look|second look' $out/log.txt | awk '{ print $9, $10 }' | tr '\n' ' '), $(tail -2 $out/log.txt | head -1 | cut -c1-60)"
done
