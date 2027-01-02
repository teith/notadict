#!/bin/bash
# Webs with other numbers side by side, to see which matter: out of the dictionaries that auf has bought and out of the free ones. What comes out of
# the first stays on the Mac, only numbers and the lists of a few words are printed.
# variants.sh <models: folder in/x> <name> own|free <languages> <knobs>…       (knobs: "kins:8,crowd:40")
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
models=$W/in/$1; name=$W/$2-$3; which=$3; langs=$4
shift 4
mkdir -p $name
if [ $which = own ]; then
  python3 $R/owndicts.py $W/dump-own > $name/dicts.txt
  from="$W/own $W/cache-own/all $name/dicts.txt"; lists=$W/parts/lists-own.tsv.gz
else
  from="$W/free $W/anew-2 $W/in/dicts.tsv"; lists=$W/parts/lists-free.tsv.gz
fi
webs=""
for knobs in "$@"; do
  out=$name/$(echo $knobs | tr -d ':,')
  mkdir -p $out
  $S web $from $out --langs=$langs --asked=$W/in/words-fold.tsv --models=$models --knobs=$knobs > $out/log.txt 2>&1
  echo "$(basename $out) $(date +%T) $(grep -E 'first round' $out/log.txt | cut -c1-12) $(tail -2 $out/log.txt | head -1 | cut -c1-60)"
  rm -f $out/*.web
  webs="$webs $out"
done
last=${webs##* }
grep -E "languages of|open:" $last/log.txt | tail -60
grep -E "words are joined|are forms|hints|relatives after|words of the same" $last/log.txt | cut -c10-170 | tail -70
python3 $R/variants.py $lists all $W/in/editors.tsv.gz $langs "${WORDS:-}" $webs
