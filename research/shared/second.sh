#!/bin/bash
# The sheets of the second step: builds, unpacks the models of the first one, and writes what the second one learns from.
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
tar xzf $W/in/models-b.tar.gz -C $W/in
bash research/shared/sheets.sh anew-2 s2 --models=$W/in/b
