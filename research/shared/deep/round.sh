#!/bin/bash
# round.sh <name> <step>…: teaches the other looks on the reader's own dictionaries.
#   build   the tool and the judge
#   words   words to teach with and words of the test
#   pairs   which pairs these words have after the first look, some of each kind of them, labelled by origins
#   first   sheets of the first state: training pairs, then all pairs of the words of the test (models: <name>/first)
#   origins the first state with what dictionaries of one language state of origins: each is read once, and the cache keeps what it states
#   second  the same after another look, and what comes of origins there (models: <name>/second)
#   pack    the numbers of the sheets without their words, to be taught with elsewhere
# KNOBS=<name>:<number>,… tries other settings. Everything stays in $W/<name>. What is there already is not made again.
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
N=$W/$1
G=$N/bin/gold
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
shift
mkdir -p "$N/bin"
say() { echo "$(date +%T) $*"; }
# web <out> <words or pairs> <models> [knobs]
web() {
    [ -f "$N/$1/done" ] && return
    rm -rf "${N:?}/$1"
    mkdir -p "$N/$1"
    local langs
    langs=$(cut -f1 "$N/$2" | sort -u | paste -sd, -)
    "$S" web "$W/own-full" "$W/cache-own/full" "$W/run/dicts-full.tsv" "$N/$1" --langs="$langs" --models="$N/$3" --asked="$N/$2" ${4:+--knobs="$4"} > "$N/$1/log" 2>&1 || { say "web $1 failed"; tail -3 "$N/$1/log"; exit 1; }
    touch "$N/$1/done"
}
sheets() { # <state> <models> [knobs]
    web "$1-teach" pairs.tsv "$2" "${3:-}"
    "$G" label "$W/gold2" "$N/$1-teach" > "$N/$1-teach/labels"
    python3 "$R/deep/weights.py" "$N/pairs.tsv" "$N/$1-teach"
    say "$1: pairs to teach with"
    web "$1-test" test.tsv "$2" "${3:-}"
    "$G" label "$W/gold2" "$N/$1-test" > "$N/$1-test/labels"
    say "$1: pairs of the test"
}
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        c++ -O3 -std=c++17 "$R/gold.cpp" -o "$G" || exit 1
        ;;
    words) python3 "$R/deep/words.py" "$W/gold2" "$W/run/full-r4" "$W/run/full-r4.asked.tsv" "$N/usual.tsv.gz" "${WORDS:-1200}" "$N/words.tsv" "$N/test.tsv" "${TEST:-200}" ;;
    pairs)
        web bare words.tsv first bare:1
        python3 "$R/deep/sample.py" "$G" "$W/gold2" "$N/bare" "$N/pairs.tsv"
        ;;
    first) sheets first first ;;
    second) sheets second second "origins:1${KNOBS:+,$KNOBS}" ;;
    origins) sheets origins first "origins:1${KNOBS:+,$KNOBS}" ;;
    pack)
        for s in "$N"/*-teach "$N"/*-test; do
            [ -f "$s/done" ] || continue
            o=$N/pack/$(basename "$s")
            mkdir -p "$o"
            cp "$s/names" "$o/"
            for x in "$s"/*.x; do
                l=$(basename "$x" .x)
                [ -f "$s/$l.gold" ] && [ ! -f "$o/$l.gz" ] && { cat "$x" "$s/$l.gold"; [ -f "$s/$l.w" ] && cat "$s/$l.w"; } | gzip -1 > "$o/$l.gz"
            done
        done
        du -sh "$N"/pack/*
        ;;
    *) echo "what is $step"; exit 1 ;;
    esac
    say "end of $step"
done
