#!/bin/bash
# The second look when a word is asked for: sheets of it, and lists out of webs with longer and shorter rows.
# fifth.sh <first models: x of in/models-x.tar.gz> <both models: folder in/y> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo test --release -p dict-core --lib related::web 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
bash $R/second.sh $1 $3-150 || exit 1
bash $R/sheets.sh anew-2 $3-60 --models=$W/in/$1 --knobs=keep:60
for how in keep:150 keep:80 keep:50 keep:150,first:0.2 keep:80,first:0.2 keep:50,first:0.2; do
  name=$3-$(echo $how | tr -d ':,.')
  echo "== $how $(date +%T)"
  LANGS=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur PARTS=${PARTS:-all} bash $R/sheets.sh anew-2 $name --models=$W/in/$2 --knobs=$how
  grep -hE "a file of|questions" $W/$name/all/log.txt | cut -c12-
done
