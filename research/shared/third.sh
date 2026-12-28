#!/bin/bash
# Lists of the web with the models of both steps, for the whole collection and smaller ones. LANGS that no model has seen
# are asked for with those learned from all. third.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/$1
tar xzf $W/in/models-$1.tar.gz -C $W/in
export LANGS=${LANGS:-deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur,rus,ita,swe,ell,por,ara}
export PARTS=${PARTS:-all small 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2}
WHY=all bash research/shared/sheets.sh anew-2 $2 --models=$W/in/$1
ls -la $W/$2/all/*.web $W/$2/small/*.web | awk '{ print $5, $9 }'
