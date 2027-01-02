#!/bin/bash
# Everything with the finished models in one go: lists of all languages, old files, harm, costs, auf's own dictionaries, small
# collections of them, and what 142 of them cost.
# last.sh <models: x of in/models-x.tar.gz> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
echo "tests $(date +%T)"
cargo test --release -p dict-core --lib related:: 2>&1 | tail -70
echo "lists $(date +%T)"
bash $R/third.sh $1 $2 || exit 1
bash $R/known.sh $1 free $2-known --why
bash $R/fourth.sh $1 $2
echo "own $(date +%T)"
bash $R/ownweb.sh $1 $2-own
echo "readers $(date +%T)"
bash $R/readers.sh $1 $2-readers
echo "phone $(date +%T)"
bash $R/phone.sh $1 j-phone
echo "end $(date +%T)"
