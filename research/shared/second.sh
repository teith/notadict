#!/bin/bash
# Sheets of the second step with models of the first one. second.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
rm -rf $W/in/$1
tar xzf $W/in/models-$1.tar.gz -C $W/in
bash research/shared/sheets.sh anew-2 $2 --models=$W/in/$1
