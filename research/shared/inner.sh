#!/bin/bash
# Words inside of longer texts in the mirror, now that the files have the texts: sheets, and other limits for how many
# words may share such a word.
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
bash research/shared/sheets.sh anew-2 s1
S=$W/target/release/examples/shared
for beside in 150 400; do
  out=$W/s1-$beside
  mkdir -p $out
  $S web $W/free $W/anew-2 $W/in/dicts.tsv $out --langs=deu,fra,pol,fin,eng,spa,nld --asked=$W/in/words-fold.tsv --knobs=beside:$beside > $out/log.txt 2>&1
  echo "$beside: $(cat $out/*.tsv | wc -l) pairs, $(tail -2 $out/log.txt | head -1)"
  tar czf $out.tar.gz -C $W --exclude='._*' s1-$beside
done
ls -la $W/s1*.tar.gz
