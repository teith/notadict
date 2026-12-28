#!/bin/bash
# The sheets of the first step: what the trees learn from. first.sh <name>
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
bash research/shared/sheets.sh anew-2 $1
