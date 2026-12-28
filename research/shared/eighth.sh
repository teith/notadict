#!/bin/bash
# The tests of the web, and new sheets: without models for the first look, with those of the first one for the second.
# eighth.sh <name> [<models: x of in/models-x.tar.gz>]
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
echo "tests $(date +%T)"
cargo test --release -p dict-core --lib related:: 2>&1 | tail -12
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
echo "sheets $(date +%T)"
if [ $# -gt 1 ]; then
  rm -rf $W/in/$2
  tar xzf $W/in/models-$2.tar.gz -C $W/in
  bash research/shared/sheets.sh anew-2 $1 --models=$W/in/$2
else
  bash research/shared/sheets.sh anew-2 $1
fi
grep -hE "rules|a file of|look" $W/$1/all/log.txt | cut -c1-150
echo "end $(date +%T)"
