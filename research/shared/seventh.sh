#!/bin/bash
# Lists out of webs that keep more relatives of a word: what is gained in families of hundreds of compounds, and what it costs.
# seventh.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/$1
tar xzf $W/in/models-$1.tar.gz -C $W/in
for keep in ${KEEPS:-80 150 300 600}; do
  echo "== $keep $(date +%T)"
  LANGS=${LANGS:-deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur} PARTS=${PARTS:-all} bash $R/sheets.sh anew-2 $2-$keep --models=$W/in/$1 --knobs=keep:$keep
  grep -hE "a file of|questions" $W/$2-$keep/all/log.txt | cut -c12-
  grep -hoE "at most +[0-9]+ MB" $W/$2-$keep/all/log.txt | awk '{ if ($3 > m) m = $3 } END { print "at most " m " MB" }'
done
