#!/bin/bash
# Lists of the web with the models of both steps, for the whole collection and smaller ones, once and in two rounds, and what they cost.
# LANGS that no model has seen are asked for with those learned from all. third.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/$1
tar xzf $W/in/models-$1.tar.gz -C $W/in
S=$W/target/release/examples/shared
all=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur,rus,ita,swe,ell,por,ara
LANGS=$all PARTS="all small 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2" bash research/shared/sheets.sh anew-2 $2 --models=$W/in/$1
LANGS=$all PARTS="all small" bash research/shared/sheets.sh anew-2 $2-two --models=$W/in/$1 --rounds=2
ls -la $W/$2/all/*.web $W/$2/small/*.web | awk '{ print $5, $9 }'
# What it takes with fewer threads, and with a language in parts.
mkdir -p $W/$2-cost
for how in "4 1" "1 1" "4 4"; do
  set -- "$1" "$2" $how
  /usr/bin/time -l $S web $W/free $W/anew-2 $W/in/dicts.tsv $W/$2-cost --langs=deu,eng --models=$W/in/$1 --threads=$3 --knobs=parts:$4 > $W/$2-cost/log-$3-$4.txt 2>&1
  echo "== threads $3, parts $4"
  grep -E "first round|a file of|real|maximum resident" $W/$2-cost/log-$3-$4.txt
done
