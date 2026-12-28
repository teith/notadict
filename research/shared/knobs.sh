#!/bin/bash
# The same web with other numbers, to see which matter. knobs.sh <languages> <name>=<knobs> ...
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | grep -E "^error|warning: unused|Finished|-->" | head -40
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
langs=$1; shift
for v in "$@"; do
  out=$W/${v%%=*}
  mkdir -p $out
  $W/target/release/examples/shared web $W/free $W/cache-free $W/in/dicts.tsv $out --langs=$langs --asked=$W/in/words-fold.tsv --knobs=${v#*=} > $out/log.txt 2>&1
  tail -1 $out/log.txt | cut -c1-200
  grep -E "hints|first look|== first" $out/log.txt | grep -E "deu|eng|first round"
  tar czf $W/${v%%=*}.tar.gz -C $W --exclude='._*' ${v%%=*}
  ls -la $W/${v%%=*}.tar.gz
done
