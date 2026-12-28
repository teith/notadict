#!/bin/bash
# Everything with the finished models in one go: lists of all languages, old files, harm, costs, auf's own dictionaries.
# last.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
echo "tests $(date +%T)"
cargo test --release -p dict-core --lib related::web 2>&1 | tail -8
echo "lists $(date +%T)"
bash $R/third.sh $1 $2 || exit 1
bash $R/fourth.sh $1 $2
echo "own $(date +%T)"
bash $R/ownweb.sh $1 $2-own
echo "end $(date +%T)"
