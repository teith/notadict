#!/bin/bash
# Sheets of the second look with what speaks against a pair, and with more relatives asked for theirs.
# sixth.sh <first models: x of in/models-x.tar.gz> <name> [knobs]
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo test --release -p dict-core --lib related::web 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/$1
tar xzf $W/in/models-$1.tar.gz -C $W/in
bash $R/sheets.sh anew-2 $2 --models=$W/in/$1 --knobs=${3:-keep:150}
PARTS=all bash $R/sheets.sh anew-2 $2-32 --models=$W/in/$1 --knobs=${3:-keep:150},asked:32
