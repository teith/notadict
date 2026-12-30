#!/bin/bash
# Lists as the app would have them: the trees know the language, but have not seen the word that is asked for nor its family. Each half of the
# words is asked for with the trees that the other half has taught.
# known.sh <models: folder in/x> free|own <out> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
models=$W/in/$1; whose=$2; out=$W/$3
shift 3
rm -rf $out
mkdir -p $out
if [ $whose = free ]; then
  cp $W/in/dicts.tsv $out/dicts.txt
  from="$W/free $W/${FREE:-anew-2}"
else
  python3 $R/owndicts.py $W/dump-own > $out/dicts.txt 2> /dev/null
  from="$W/own $W/cache-own/all"
fi
for h in 0 1; do
  mkdir -p $out/$h $models/half$h
  for step in 1 2 3; do cp $models/half$h.$step.txt $models/half$h/all.$step.txt; done
  gzip -dc $R/lists/halves.tsv.gz | awk -F'\t' -v h=$h '$3 == h { print $1 "\t" $2 }' > $out/asked-$h.tsv
  $S web $from $out/dicts.txt $out/$h --langs=${LANGS:-deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur} --asked=$out/asked-$h.tsv --models=$models/half$h "$@" > $out/log-$h.txt 2>&1
done
for f in $out/0/*.tsv; do cat $f $out/1/$(basename $f) > $out/$(basename $f); done
rm -rf $out/0 $out/1
echo "$whose, half of the words known $(date +%T): $(cat $out/*.top.tsv | wc -l) lines"
