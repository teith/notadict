#!/bin/bash
# What the trees learn from, for all free dictionaries and for smaller collections of them.
# sheets.sh <cache> <name> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
cache=$1; name=$2; shift 2
langs=deu,fra,pol,fin,eng,spa,nld
mkdir -p $W/$name
for part in all 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2 0.06-1 0.06-2; do
  out=$W/$name/$part
  mkdir -p $out
  if [ $part = all ]; then cp $W/in/dicts.tsv $out/dicts.txt
  else awk -v s=${part#*-} -v q=${part%-*} 'BEGIN { srand(s) } rand() < q' $W/in/dicts.tsv > $out/dicts.txt; fi
  $S web $W/free $W/$cache $out/dicts.txt $out --langs=$langs --asked=$W/in/words-fold.tsv "$@" > $out/log.txt 2>&1
  echo "$part: $(wc -l < $out/dicts.txt) dictionaries, $(cat $out/*.tsv | wc -l) pairs, $(grep -E 'deu: .* first look|deu: .* second look' $out/log.txt | tail -1)"
done
tar czf $W/$name.tar.gz -C $W --exclude='._*' --exclude='*.web' $name
ls -la $W/$name.tar.gz
