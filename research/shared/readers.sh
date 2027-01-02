#!/bin/bash
# What small collections gain, as readers have them: ten dictionaries between English or German and Russian, or fifteen of several
# languages, out of those that auf has bought. Everything stays on the Mac, only numbers are printed.
# readers.sh <models: folder in/x> <name> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
models=$1; out=$W/$2
shift 2
rm -rf $out
mkdir -p $out/ask
python3 $R/readers.py $W/dump-own $out || exit 1
grep -E "^(eng|deu|fra|spa)	" $W/run/words.tsv > $out/words.tsv
for i in 0 1 2 3 4 5 6 7; do
  $S ask $W/own $W/cache-own/all $out/words.tsv $out/ask/$i.jsonl.gz --sets=$out/sets.json --plain --part=$i/8 > $out/ask/$i.log 2>&1 &
done
wait
python3 $R/lists.py $out/ask $out/lists.tsv.gz
for set in enru-1 enru-2 enru-3 deru-1 deru-2 deru-3 many-1 many-2 many-3; do
  case $set in enru*) langs=eng; mirror=eng,rus ;; deru*) langs=deu; mirror=deu,rus ;; *) langs=eng,deu,fra,spa; mirror=$langs,rus,ita ;; esac
  /usr/bin/time -l $S web $W/own $W/cache-own/all $out/$set/dicts.txt $out/$set --langs=$mirror --asked=$W/in/words-fold.tsv --models=$W/in/$models "$@" > $out/$set/log.txt 2>&1
  echo "== $set: $(wc -l < $out/$set/dicts.txt) dictionaries, $(grep -E ' real ' $out/$set/log.txt | awk '{ print $1 }') s"
  python3 $R/measure.py $out/lists.tsv.gz $set $out/$set $W/in/editors.tsv.gz $langs
  python3 $R/meaning.py $out/lists.tsv.gz $set $out/$set $W/in/thesauri.tsv.gz $langs
done
