#!/bin/bash
# Lists of the web with the models of both steps, for the whole collection and smaller ones, once and in two rounds, and what they cost.
# LANGS that no model has seen are asked for with those learned from all.
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/c
tar xzf $W/in/models-c.tar.gz -C $W/in
S=$W/target/release/examples/shared
all=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur,rus,ita,swe,ell,por
LANGS=$all PARTS="all small 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2" bash research/shared/sheets.sh anew-2 c1 --models=$W/in/c
LANGS=$all PARTS="all small" bash research/shared/sheets.sh anew-2 c2 --models=$W/in/c --rounds=2
ls -la $W/c1/all/*.web $W/c1/small/*.web | awk '{ print $5, $9 }'
# What it takes with fewer threads, and with a language in parts.
mkdir -p $W/c1-cost
for how in "4 1" "1 1" "4 4"; do
  set -- $how
  /usr/bin/time -l $S web $W/free $W/anew-2 $W/in/dicts.tsv $W/c1-cost --langs=deu,eng --models=$W/in/c --threads=$1 --knobs=parts:$2 > $W/c1-cost/log-$1-$2.txt 2>&1
  echo "== threads $1, parts $2"
  grep -E "first round|a file of|real|maximum resident" $W/c1-cost/log-$1-$2.txt
done
