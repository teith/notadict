#!/bin/bash
# round.sh <name> <step>…: teaches the other looks on the reader's own dictionaries.
#   build   the tool, the judge and the teacher
#   dicts   the list of dictionaries with their languages, as the app knows them now, but those whose names $LEAVE matches: the judge's origins
#           come from the English Wiktionary, so nobody may learn from that or be judged with it
#   words   words to teach with and words of the test
#   look    the trees of the first look, 1, out of all pairs that it sees of these words, labelled by origins: <name>/first, and in <name>/look.txt how
#           many strangers they let through. What a few dictionaries see of some of the words is among them, as below
#   pairs   which pairs these words have after the first look, and which ones origins join, some of each kind of them, labelled by origins
#   origins sheets of the first state: those pairs and all pairs of the words of the test, with what dictionaries of one language state of origins;
#           each is read once, and the cache keeps what it states (models: <name>/first). Then what a few dictionaries of each language make of
#           some of the pairs and of the words of the test: $FEW says of how many, and has a letter for which of them
#   teach   the trees of another look, 4 and 5, out of these: <name>/second, and in <name>/first.txt how many strangers they let through. $FREE is a folder
#           with sheets of the same kind that were made of another collection: both teach together
#   second  the same sheets after another look (models: <name>/second)
#   last    the trees for the question itself, 2 and 6, out of these: <name>/last, and in <name>/last.txt how many strangers they let through
#   shown   lists of the words of the test, each language by trees that saw neither it nor a near one, out of all dictionaries and out of a few that
#           nobody has learned from; <name>/shown.txt says how right they are
#   app     puts all of them into the source, with the order that $ORDER has
#   pack    the numbers of the sheets without their words, to be taught with elsewhere
# KNOBS=<name>:<number>,… tries other settings. Everything stays in $W/<name>. What is there already is not made again.
set -u
W=${W:-/Users/art42/work/notadict-shared}
R=$W/src/research/shared
S=$W/target/release/examples/shared
N=$W/$1
G=$N/bin/gold
# What the judge knows of origins, made by research/shared/origins.
GOLD=${GOLD:-$W/gold5/pack}
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
shift
mkdir -p "$N/bin"
say() { echo "$(date +%T) $*"; }
# "m" is one that explains the words in their own language.
FEW=${FEW:-1a,1b,1c,1d,1e,1f,1g,1h,3a,3b,3c,3d,3e,3f,10a,10b,10c,10d,30a,30b,m0,m1,m2,m3}
# web <out> <words or pairs> <models> <knobs> [sets of a few dictionaries]
web() {
    local langs what=${2%.tsv}
    [ -f "$N/$1/done.$what" ] && return
    mkdir -p "$N/$1"
    langs=$(cut -f1 "$N/$2" | sort -u | paste -sd, -)
    "$S" web "$W/own-full" "$W/cache-own/full" "$W/run/dicts-full.tsv" "$N/$1" --langs="$langs" --models="$N/$3" --asked="$N/$2" --knobs="$4" ${5:+--few="$5"} > "$N/$1/log.$what" 2>&1 || { say "web $1 failed"; tail -3 "$N/$1/log.$what"; exit 1; }
    touch "$N/$1/done.$what"
}
sheets() { # <state> <models> <words or pairs> <those for a few dictionaries> <what pairs stand for>
    local to=$1-sheets knobs="origins:1${KNOBS:+,$KNOBS}" i sets
    web "$to" "$3.tsv" "$2" "$knobs"
    say "$1: all dictionaries"
    # Each third of the sets is asked for another third of the pairs.
    for i in 0 1 2; do
        sets=$(echo "$FEW" | tr , '\n' | awk -v i=$i 'NR % 3 == i' | paste -sd, -)
        web "$to" "$4.$i.tsv" "$2" "$knobs" "$sets"
        say "$1: a few dictionaries, $i"
    done
    STRICT=1 "$G" label "$GOLD" "$N/$to" "$N/$to"/*/ > "$N/$to/labels" || { say "no labels"; exit 1; }
    python3 "$R/deep/weights.py" "$5" "$N/test.tsv" "$N/$to" "$N/$to"/*/ || exit 1
}
for step in "$@"; do
    say "== $step"
    case $step in
    build)
        (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -2) || exit 1
        c++ -O3 -std=c++17 "$R/gold.cpp" -o "$G" && c++ -O3 -std=c++17 -pthread "$R/deep/teach.cpp" -o "$N/bin/teach" || exit 1
        ;;
    dicts)
        "$S" dicts "$W/own-full" "$W/cache-own/full" "$N/dicts" > "$N/dicts.log" 2>&1 && python3 "$R/owndicts.py" "$N/dicts" | grep -vE "${LEAVE:-^\$}" > "$N/dicts.tsv" && [ -s "$N/dicts.tsv" ] || { say "no list of dictionaries"; exit 1; }
        [ -f "$W/run/dicts-full.was.tsv" ] || cp "$W/run/dicts-full.tsv" "$W/run/dicts-full.was.tsv"
        cp "$N/dicts.tsv" "$W/run/dicts-full.tsv"
        ;;
    words)
        : > "$N/none"
        mkdir -p "$N/lists"
        "$S" web "$W/own-full" "$W/cache-own/full" "$W/run/dicts-full.tsv" "$N/lists" --langs="$(cut -f2 "$W/run/dicts-full.tsv" | sort -u | paste -sd, -)" --asked="$N/none" --list=1 > "$N/lists/log" 2>&1 || { say "no lists of words"; exit 1; }
        python3 "$R/deep/words.py" "$GOLD" "$N/lists" "$W/run/full-r4.asked.tsv" "$N/usual.tsv.gz" "${WORDS:-1200}" "$N/words.tsv" "$N/test.tsv" "${TEST:-200}"
        ;;
    look)
        cat "$N/words.tsv" "$N/test.tsv" > "$N/look.tsv"
        for i in 0 1 2; do
            { awk -v i=$i 'NR % 12 == i' "$N/words.tsv"; awk 'NR % 5 == 0' "$N/test.tsv"; } > "$N/look.$i.tsv"
        done
        # There is no folder of this name, and without trees all is kept that is seen.
        sheets look none look look /dev/null
        PAIRS=${LOOKED:-40000} "$N/bin/teach" look "$N/first" "$N/look-sheets" > "$N/look.txt" || { say "nothing was taught"; exit 1; }
        grep mean "$N/look.txt"
        ;;
    pairs)
        web bare words.tsv first "bare:1,origins:1${KNOBS:+,$KNOBS}"
        STRICT=1 python3 "$R/deep/sample.py" "$G" "$GOLD" "$N/bare" "$N/pairs.tsv"
        cat "$N/pairs.tsv" "$N/test.tsv" > "$N/asked.tsv"
        # The words are in their order, so every fifth of a language is as good as any.
        for i in 0 1 2; do
            { awk -v i=$i 'NR % 3 == i' "$N/pairs.tsv"; awk 'NR % 5 == 0' "$N/test.tsv"; } > "$N/few.$i.tsv"
        done
        ;;
    origins) sheets origins first asked few "$N/pairs.tsv" ;;
    second) sheets second second asked few "$N/pairs.tsv" ;;
    teach)
        [ -z "${FREE:-}" ] || ln -sfn "$FREE" "$N/origins-sheets/free"
        "$N/bin/teach" first "$N/second" "$N/origins-sheets" > "$N/first.txt" || { say "nothing was taught"; exit 1; }
        cp "$N/first"/*.1.txt "$N/second/"
        grep mean "$N/first.txt"
        ;;
    last)
        "$N/bin/teach" second "$N/last" "$N/second-sheets" > "$N/last.txt" || { say "nothing was taught"; exit 1; }
        grep mean "$N/last.txt"
        ;;
    shown)
        mkdir -p "$N/unseen"
        cp "$N/second"/*.[145].txt "$N/last"/*.[26].txt "$N/unseen/"
        python3 -c 'import sys, zlib; open(sys.argv[2], "wb").write(zlib.decompress(open(sys.argv[1], "rb").read(), -15))' "$W/src/crates/core/src/related/trees/3.z" "$N/unseen/all.3.txt"
        web shown test.tsv unseen origins:1
        cp "$N/test.tsv" "$N/again.tsv"
        web shown again.tsv unseen origins:1 "${NEW:-1y,1z,3y,3z,10y,10z,30y,30z,my,mz}"
        python3 "$R/deep/few.py" "$G" "$GOLD" "$N/shown" > "$N/shown.txt" && head -9 "$N/shown.txt"
        ;;
    app)
        python3 - "$W/src/crates/core/src/related/trees" "1=$N/first" "2=$N/last" "6=$N/last" "4=$N/second" "5=$N/second" ${ORDER:+"3=$ORDER"} <<'P' || exit 1
import sys, zlib
for what in sys.argv[2:]:
    i, folder = what.split("=", 1)
    z = zlib.compressobj(9, zlib.DEFLATED, -15)
    data = z.compress(open(f"{folder}/all.{i}.txt", "rb").read()) + z.flush()
    open(f"{sys.argv[1]}/{i}.z", "wb").write(data)
    print(f"trees {i}: {len(data)} bytes")
P
        ;;
    pack)
        for s in "$N"/{origins,second}-sheets{,/*/}; do
            [ -f "$s/names" ] || continue
            o=$N/pack/${s#"$N/"}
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
