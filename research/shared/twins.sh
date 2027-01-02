#!/bin/bash
# Words that only marks tell apart ("fordern" and "fördern"), out of all free dictionaries: with a list for each of them and without.
# twins.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
langs=deu,fra,spa,pol,fin
gzip -dc $R/lists/twins.tsv.gz > $W/in/twins.tsv
awk -F'\t' '!seen[$1 $2]++ { print $1 "\t" $2 } { print $1 "\t=" $3 }' $W/in/twins.tsv > $W/in/words-twins.tsv
for way in 0 1; do
  mkdir -p $W/$2/$way
  $S web $W/free $W/anew-2 $W/in/dicts.tsv $W/$2/$way --langs=$langs --asked=$W/in/words-twins.tsv --models=$W/in/$1 --knobs=twins:$way > $W/$2/$way/log.txt 2>&1
  echo "twins:$way $(date +%T) $(tail -2 $W/$2/$way/log.txt | head -1 | cut -c1-80)"
done
grep -hE "marks tell|with which|a file of" $W/$2/*/log.txt | cut -c1-150
python3 $R/twins.py score $W/in/twins.tsv $langs $W/$2/0 $W/$2/1
for w in fordern fördern schütz schutz bar bär schon schön losen lösen côte côté pêche péché mais maïs sąd sad año ano; do
  for f in $W/$2/1/*.twins.tsv; do
    for kind in family same; do
      awk -F'\t' -v w=$w -v k=$kind '$1 == w && $2 == k && n++ < 12 { s = s " " ($4 == "" ? $3 : $4) } END { if (s) print w " " k ":" s }' $f
    done
  done
done
