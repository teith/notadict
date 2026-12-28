#!/bin/bash
# What it costs to make the files of all free dictionaries anew: as the app does now, and with the texts themselves (mode 2).
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo test --release -p dict-core says 2>&1 | grep -E "^error|^warning: unused|^test |panicked|-->|test result: .* [1-9][0-9]* passed" | head -60
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
S=$W/target/release/examples/shared
for mode in 0 2; do
  mkdir -p $W/anew-$mode
  /usr/bin/time -l $S prepare $W/free $W/anew-$mode --mode=$mode > $W/anew-$mode.log 2>&1
  grep -E "^in all|maximum resident|real" $W/anew-$mode.log
  sort -t$'\t' -k4 -rn $W/anew-$mode.log | head -6
done
