#!/bin/bash
# round.sh <name> <step>…: what answers to what in two languages, taught and judged on the reader's own dictionaries.
#   build   the tool, the teacher and the judge
#   pairs   words of one meaning in two languages, and what the judge knows of them: <name>/known.tsv, numbers without words. $PAIRS: of which
#           languages ("de-en es-it …"); otherwise each language with those $NEAR that it has the most in common with
#   teach   the trees out of these, and of $MORE if there are others of the same kind
#   app     puts them into the source, and builds the tool again
#   tables  the tables of $TABLES, and how many of the pairs in them are right
# Everything stays in $W/<name>. What is there already is not made again. $W/gold5/abroad has the lists that ../origins/origins.cpp writes.
set -u
W=${W:-/Users/art42/work/notadict-shared}
DICTS=${DICTS:-$W/own-full}
CACHE=${CACHE:-$W/cache-own/full}
GOLD=${GOLD:-$W/gold5/abroad}
R=$W/src/research/shared
S=${S:-$W/target/release/examples/shared}
N=$W/$1
TABLES=${TABLES:-de-en es-it es-fr ru-pl la-de la-it en-fr en-ru de-nl en-la cs-pl ru-cs fi-hu el-en de-ru uk-ru tr-en hu-de la-fr la-es en-pl it-en}
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$W/target}
shift
mkdir -p "$N"
say() { echo "$(date +%T) $*"; }
build() { (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -1) && [ -x "$S" ]; }
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        build || exit 1
        c++ -O3 -std=c++20 -pthread "$R/abroad/judge.cpp" -o "$N/judge" && c++ -O3 -std=c++20 -pthread "$R/sounds/teach.cpp" -o "$N/teach" || exit 1
        ;;
    pairs)
        [ -s "$N/known.tsv" ] && { say "there already"; continue; }
        # shellcheck disable=SC2086
        "$S" sound-pairs --most=20000 ${NEAR:+--near="$NEAR"} "$DICTS" "$CACHE" ${PAIRS:-} > "$N/pairs.tsv" 2> "$N/pairs.log" || { tail -3 "$N/pairs.log"; exit 1; }
        cut -f1-4 "$N/pairs.tsv" | "$N/judge" ask "$GOLD" > "$N/codes.txt" || exit 1
        paste "$N/codes.txt" "$N/pairs.tsv" | awk -F'\t' -v OFS='\t' '$1 != 0 { two = $2 OFS $4; $2 = $3 = $4 = $5 = ""; sub(/\t+/, OFS); sub(/\t/, OFS two OFS); print }' > "$N/known.part" && mv "$N/known.part" "$N/known.tsv"
        say "$(wc -l < "$N/pairs.tsv") pairs, $(wc -l < "$N/known.tsv") known"
        rm -f "$N/pairs.tsv" "$N/codes.txt"
        ;;
    # shellcheck disable=SC2086
    teach) "$N/teach" "$N/10.txt" "$N/known.tsv" ${MORE:-} | tee "$N/teach.txt" || exit 1 ;;
    app)
        python3 -c 'import sys, zlib; z = zlib.compressobj(9, zlib.DEFLATED, -15); d = z.compress(open(sys.argv[1], "rb").read()) + z.flush(); open(sys.argv[2], "wb").write(d); print(len(d), "bytes")' "$N/10.txt" "$W/src/crates/core/src/related/trees/10.z" && build || exit 1
        ;;
    tables)
        mkdir -p "$N/tables"
        for two in $TABLES; do "$S" sounds "$DICTS" "$CACHE" "${two%-*}" "${two#*-}" > "$N/tables/$two.tsv" 2> "$N/tables/$two.time" || exit 1; done
        python3 "$R/sounds/tables.py" "$N/judge" "$GOLD" "$N"/tables/*.tsv | tee "$N/tables.txt"
        ;;
    *) echo "what is $step"; exit 1 ;;
    esac
    say "end of $step"
done
