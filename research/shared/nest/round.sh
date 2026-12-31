#!/bin/bash
# round.sh <name> <step>…: teaches on the reader's own dictionaries which word each word of a family is made of.
#   build   the tool and the teacher
#   sheets  numbers of the words in the lists of $SHOWN, which `shared shown` has written, by the webs in the cache
#   teach   the trees out of these and of the sheets in the folders $MORE, and how often they are right, each language by trees that saw neither it
#           nor a near one
#   judge   the same of whole nests, which <name>/nests/nests.txt has for reading
#   app     puts the trees that all languages have taught into the source
# Everything stays in $W/<name>. $W/gold4/made has the files that ../origins/origins.cpp writes, packed.
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
N=$W/$1
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
shift
mkdir -p "$N"
say() { echo "$(date +%T) $*"; }
# Four parts at once, each with languages of its own.
nests() { # <out> [flags]
    local out=$1 i
    shift
    mkdir -p "$out"
    # A word that several files have is taken from the first one.
    [ -f "$N/shown.tsv" ] || awk -F'\t' '{k = $1 FS $2; if (!(k in of)) of[k] = FILENAME} of[k] == FILENAME' $SHOWN > "$N/shown.tsv"
    for i in 0 1 2 3; do
        cut -f1 "$N/shown.tsv" | sort | uniq -c | sort -rn | awk -v i=$i 'NR % 4 == i {print $2}' > "$out/langs.$i"
        awk -F'\t' 'NR == FNR {l[$1]; next} $1 in l' "$out/langs.$i" "$N/shown.tsv" > "$out/shown.$i"
        "$S" nest "$W/own-full" "$W/cache-own/full" "$out/shown.$i" "$W/gold4/made" "$out/$i" "$@" > "$out/log.$i" 2>&1 &
    done
    wait
}
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        c++ -O3 -std=c++20 -pthread "$R/nest/teach.cpp" -o "$N/teach" || exit 1
        ;;
    sheets)
        nests "$N/parts"
        mkdir -p "$N/sheets"
        mv "$N"/parts/?/*.x "$N"/parts/?/*.gold "$N/sheets/" && cp "$N/parts/0/names" "$N/sheets/" || { say "no sheets"; tail -3 "$N"/parts/log.*; exit 1; }
        ls "$N/sheets" | grep -c gold
        ;;
    teach) TREES=${TREES:-160} LEAVES=${LEAVES:-31} "$N/teach" "$N/trees" "$N/sheets" ${MORE:-} > "$N/teach.txt" && grep from "$N/teach.txt" ;;
    judge)
        nests "$N/nests" --trees="$N/trees"
        cat "$N"/nests/?/nests.txt > "$N/nests/nests.txt"
        # Languages with a hundred words and more.
        cat "$N"/nests/log.? | awk -F'\t' 'NF == 7 && $1 != "mean" {print; if ($2 + $5 >= 100) {n++; a += $3; b += $4; c += $6; d += $7}} END {printf "mean of %d\t\t%.1f\t%.1f\t\t%.1f\t%.1f\n", n, a / n, b / n, c / n, d / n}' > "$N/judge.txt"
        tail -1 "$N/judge.txt"
        ;;
    app)
        python3 - "$N/trees/all.7.txt" "$W/src/crates/core/src/related/trees/7.z" <<'P'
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
