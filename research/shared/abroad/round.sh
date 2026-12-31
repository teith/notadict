#!/bin/bash
# round.sh <name> <step>…: teaches the table of letters on the reader's own dictionaries, and judges what the app finds with it.
#   build   the tool, the teacher and the judge
#   pairs   words of different languages that the dictionaries translate by one another
#   teach   the table out of these pairs, and how many relatives it finds among them; then the same of the table that is in the source now
#   app     puts the new one into the source (build again before `ask`)
#   ask     what the app finds for some words of each language, $EACH of them
#   judge   how right that is, and $STRANGERS of the strangers it is surest of
# Everything stays in $W/<name>. What is there already is not made again. $W/gold4/abroad has the lists that ../origins/origins.cpp writes.
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
Z=$W/src/crates/core/src/related/trees/letters.z
N=$W/$1
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
shift
mkdir -p "$N"
say() { echo "$(date +%T) $*"; }
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        for p in letters judge; do c++ -O3 -std=c++20 -pthread "$R/abroad/$p.cpp" -o "$N/$p" || exit 1; done
        ;;
    pairs) [ -f "$N/pairs.tsv" ] || { "$S" translations "$W/own-full" "$W/cache-own/full" "$N/pairs.part" > "$N/pairs.log" 2>&1 && mv "$N/pairs.part" "$N/pairs.tsv"; } || { say "no pairs"; tail -3 "$N/pairs.log"; exit 1; } ;;
    teach)
        mkdir -p "$N/table"
        "$N/letters" "$N/pairs.tsv" "$N/table" > "$N/teach.log" 2>&1 || { say "nothing was taught"; tail -3 "$N/teach.log"; exit 1; }
        python3 -c 'import sys, zlib; open(sys.argv[2], "wb").write(zlib.decompress(open(sys.argv[1], "rb").read(), -15))' "$Z" "$N/was.bin"
        "$N/judge" letters "$W/gold4/abroad" "$N/pairs.tsv" "$N/table/letters.bin" > "$N/table.txt"
        "$N/judge" letters "$W/gold4/abroad" "$N/pairs.tsv" "$N/was.bin" > "$N/was.txt"
        head -20 "$N/teach.log"
        for t in table was; do echo "$t"; sed -n '1,2p;$p' "$N/$t.txt"; done
        ;;
    app)
        python3 - "$N/table/letters.bin" "$Z" <<'P'
import sys, zlib
z = zlib.compressobj(9, zlib.DEFLATED, -15)
data = z.compress(open(sys.argv[1], "rb").read()) + z.flush()
open(sys.argv[2], "wb").write(data)
print(len(data), "bytes")
P
        ;;
    ask)
        [ -f "$N/words.tsv" ] || python3 "$R/shown.py" words "$W/run/full-r4.asked.tsv" "${EACH:-100}" "$W/cache-own/full" "$N/words.tsv"
        "$S" abroad "$W/own-full" "$W/cache-own/full" "$N/words.tsv" "$N/shown.tsv" > "$N/ask.log" 2>&1 || { say "nothing was found"; tail -3 "$N/ask.log"; exit 1; }
        tail -1 "$N/ask.log"
        ;;
    judge) "$N/judge" answers "$W/gold4/abroad" "$N/shown.tsv" "${STRANGERS:-100}" > "$N/shown.txt" && head -12 "$N/shown.txt" | cut -c1-600 ;;
    *) echo "what is $step"; exit 1 ;;
    esac
    say "end of $step"
done
