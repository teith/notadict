#!/bin/bash
# One web out of all free dictionaries: builds the example and runs it, first on two small languages.
# web.sh <where to write> <languages> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -40
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
out=$1; langs=$2; shift 2
mkdir -p $W/$out
/usr/bin/time -l $W/target/release/examples/shared web $W/free $W/cache-free $W/in/dicts.tsv $W/$out --langs=$langs --asked=$W/in/words-fold.tsv "$@" 2>&1 | tee $W/$out/log-$(echo $langs | cut -c1-20).txt
ls -la $W/$out | head -40
