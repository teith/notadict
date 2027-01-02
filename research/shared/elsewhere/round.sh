#!/bin/bash
# round.sh <name> <step>…: teaches on the reader's own dictionaries what the relatives of two words in other languages say of these two, and tells
# what comes of it in the lists.
#   build   the tool, the teacher and the judge of lists
#   words   which words the lists are judged by, $TEST of each language
#   sheet   the numbers of $WORDS words of each language that have relatives in others. The first time dictionaries are read for what single articles
#           say, and the cache keeps that
#   teach   the trees, and how many strangers are left, each language by trees that saw neither it nor a near one
#   webs    the webs of the cache once more, each by such trees, in <name>/webs
#   lists   how right the lists are before and after
#   app     puts the trees that all languages have taught into the source
# Everything stays in $W/<name>. $GOLD has the origins of words, $USUAL the usual words of each language. The webs of the cache have to be made with the
# knobs abroad:0,settle:0.
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
GOLD=${GOLD:-$W/gold5/pack}
N=$W/$1
USUAL=${USUAL:-$N/usual.tsv.gz}
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
shift
mkdir -p "$N"
say() { echo "$(date +%T) $*"; }
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        for p in teach lists; do c++ -O3 -std=c++20 -pthread "$R/elsewhere/$p.cpp" -o "$N/$p" || exit 1; done
        ;;
    words) python3 "$R/elsewhere/words.py" "$GOLD" "$USUAL" "${TEST:-300}" "$N/test.tsv" || exit 1 ;;
    sheet)
        "$S" elsewhere "$W/own-full" "$W/cache-own/full" --asked="${WORDS:-3000}" --out="$N/sheet" > "$N/sheet.log" 2>&1 || { say "no sheet"; tail -3 "$N/sheet.log"; exit 1; }
        tail -5 "$N/sheet.log"
        ;;
    teach) "$N/teach" "$GOLD" "$N/sheet" "$N/trees" > "$N/teach.txt" && head -1 "$N/teach.txt" || exit 1 ;;
    webs)
        mkdir -p "$N/webs"
        "$S" elsewhere "$W/own-full" "$W/cache-own/full" --trees="$N/trees/folds" --to="$N/webs" > "$N/webs.log" 2>&1 || { say "no webs"; tail -3 "$N/webs.log"; exit 1; }
        tail -1 "$N/webs.log"
        ;;
    lists)
        # Only of languages that have both.
        awk -F'\t' 'NR == FNR {l[$1]; next} $1 in l' "$N/trees/folds" "$N/test.tsv" > "$N/asked.tsv"
        for f in "$W/cache-own/full:before" "$N/webs:after"; do "$S" circles "${f%:*}" "$N/asked.tsv" "$N/${f##*:}.tsv" || exit 1; done
        "$N/lists" "$GOLD" "$N/before.tsv" "$N/after.tsv" > "$N/lists.txt" && tail -2 "$N/lists.txt"
        ;;
    app)
        python3 - "$N/trees/all.8.txt" "$W/src/crates/core/src/related/trees/8.z" <<'P'
import sys, zlib
z = zlib.compressobj(9, zlib.DEFLATED, -15)
data = z.compress(open(sys.argv[1], "rb").read()) + z.flush()
open(sys.argv[2], "wb").write(data)
print(len(data), "bytes")
P
        ;;
    *) echo "what is $step"; exit 1 ;;
    esac
    say "end of $step"
done
