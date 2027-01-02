#!/bin/bash
# final.sh <name> <step>…: the webs of all dictionaries of the reader with the trees that are in the app.
#   build   the tool, the judge, and the trees as text in in/<name>
#   webs    all languages, with the words that the judge asks for (run/full-r4.asked.tsv)
#   judge   relatives and strangers by origins
#   ask     the lists of the words in in/*.asked.tsv out of the same webs
#   app     the webs again, made as the app makes them, into the cache, and the lists as a reader sees them, judged
#   order   the order of the lists, taught anew on these webs and on those of some of the dictionaries, and judged too
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
name=$1
N=$W/run/$name
M=$W/in/$name
GOLD=${GOLD:-$W/gold5/pack}
shift
say() { echo "$(date +%T) $*"; }
# web <out> <dictionaries> <languages> <asked>
web() {
    [ -f "$1/done" ] && return
    rm -rf "${1:?}"
    mkdir -p "$1"
    "$S" web "$W/own-full" "$W/cache-own/full" "$2" "$1" --langs="$3" --models="$M" --asked="$4" --knobs=origins:1 > "$1/log" 2>&1 || { say "web $1 failed"; tail -3 "$1/log"; exit 1; }
    touch "$1/done"
}
eleven=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        mkdir -p "$W/bin" "$M" "$W/in/lists"
        c++ -O3 -std=c++17 -pthread "$R/gold.cpp" -o "$W/bin/gold" && c++ -O3 -std=c++17 -pthread "$R/teach.cpp" -o "$W/bin/teach" || exit 1
        python3 - "$W/src/crates/core/src/related/trees" "$M" <<'P'
import sys, zlib
for i in "123456": open(f"{sys.argv[2]}/all.{i}.txt", "wb").write(zlib.decompress(open(f"{sys.argv[1]}/{i}.z", "rb").read(), -15))
P
        for l in akin editors made common halves; do gzip -dc "$R/lists/$l.tsv.gz" > "$W/in/lists/$l.tsv"; done
        ;;
    webs) web "$N" "$W/run/dicts-full.tsv" "$(cat "$W/run/full-r4.langs")" "$W/run/full-r4.asked.tsv" ;;
    judge) "$W/bin/gold" judge "$GOLD" "$N" > "$W/run/$name.judge.txt" ;;
    app)
        [ -f "$W/run/$name.weave.log" ] || "$S" weave "$W/own-full" "$W/cache-own/full" ziehen > "$W/run/$name.weave.log" 2>&1 || { say "weave failed"; tail -3 "$W/run/$name.weave.log"; exit 1; }
        python3 "$R/shown.py" words "$W/run/full-r4.asked.tsv" 40 "$W/cache-own/full" "$W/run/$name.shown.words.tsv"
        "$S" shown "$W/own-full" "$W/cache-own/full" "$W/run/$name.shown.words.tsv" "$W/run/$name.shown.tsv"
        python3 "$R/shown.py" "$W/bin/gold" "$GOLD" "$W/run/$name.shown.tsv" > "$W/run/$name.shown.judge.txt"
        python3 "$R/shown.py" "$W/bin/gold" "$GOLD" "$W/run/$name.shown.tsv" own > "$W/run/$name.shown.own.txt"
        ;;
    ask) for a in "$W"/in/*.asked.tsv; do "$S" lists "$N" "$a" "$M" "$N/$(basename "$a" .asked.tsv)"; done ;;
    order)
        for part in 0.3-1 0.12-1; do
            awk -v s="${part#*-}" -v q="${part%-*}" 'BEGIN { srand(s) } rand() < q' "$W/run/dicts-full.tsv" > "$W/run/$name-$part.tsv"
            web "$N-$part" "$W/run/$name-$part.tsv" $eleven "$W/in/words-fold.tsv"
            rm -f "$N-$part"/*.web
        done
        "$S" lists "$N" "$W/in/words-fold.tsv" "$M" "$N/order"
        mkdir -p "$M/order"
        "$W/bin/teach" order "$W/in/lists" "$R/eye" "$M/order" "$N/order" "$N-0.3-1" "$N-0.12-1"
        cp "$M"/all.[12456].txt "$M/order/"
        # Each language in the order that the others teach.
        "$S" lists "$N" "$W/run/full-r4.asked.tsv" "$M/order" "$N-ordered"
        ln -sf "$N"/*.words "$N-ordered/"
        "$W/bin/gold" judge "$GOLD" "$N-ordered" > "$W/run/$name.ordered.judge.txt"
        ;;
    *) echo "what is $step"; exit 1 ;;
    esac
    say "end of $step"
done
