#!/bin/bash
# What copies of a dictionary and one with all its articles at the wrong words do to the lists. harm.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
LANGS=${LANGS:-deu,fra,pol}
run() { # <name> <dicts> [options]
  out=$W/$name/$1; dicts=$2; shift 2
  mkdir -p $out
  $S web $W/free $W/anew-2 $dicts $out --langs=$LANGS --asked=$W/in/words-fold.tsv --models=$W/in/$models "$@" > $out/log.txt 2>&1
  tail -1 $out/log.txt
}
models=$1; name=$2
mkdir -p $W/$name
D=$W/in/dicts.tsv
# Every dictionary of the biggest ones five times: once with the weights that copies get, once as if each were its own.
awk -F'\t' '$1 ~ /^(fd-deu-eng|fd-eng-deu|fd-fra-eng|fd-eng-fra|fd-pol-eng|fd-eng-pol|d-de-en-german-english)$/ { for (i = 0; i < 4; i++) print }' $D > $W/$name/more.tsv
wc -l $W/$name/more.tsv
cat $D $W/$name/more.tsv > $W/$name/five.tsv
run five $W/$name/five.tsv
run five-each $W/$name/five.tsv --knobs=copies:0
# The same ones once more, with every article one word too far.
sort -u $W/$name/more.tsv | awk -F'\t' '{ print $0 "\t1" }' > $W/$name/wrong.tsv
cat $D $W/$name/wrong.tsv > $W/$name/shifted.tsv
run shifted $W/$name/shifted.tsv
tar czf $W/$name.tar.gz -C $W --exclude='._*' --exclude='*.web' $name
ls -la $W/$name.tar.gz
