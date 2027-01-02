#!/bin/bash
# whole.sh <name> <step>…: all trees of the web taught anew, in the order in which they depend on each other, and the webs made with them.
#   looks     the first look, another look and the question: trees 1, 4, 5, 2 and 6 (deep/round.sh)
#   webs      the webs with these, without what comes after
#   abroad    what other languages say of two words: trees 8 (elsewhere/round.sh), and the webs looked through with them
#   few       collections of a few dictionaries of each language out of the large one ($SETS: how many, and a letter for which of them), and their webs
#   settling  what the best known words of two families say, trees 9, and the question on webs as they are, trees 2 (webs/round.sh), and the webs
#             settled with them
#   judge     the lists as a reader sees them for the words of $ASKED (lines of a language and a word) and the pairs of ../textbook, judged by origins
# What is there already is not made again. Everything stays in $W/<name>, and the webs in $W/cache-own/full; those that were there before are moved to
# $W/<name>/before. $W/src is the source that gets the trees, $W/own-full has the dictionaries. $GOLD: the packs of ../origins. $LEAVE: names of
# dictionaries that nobody learns from, $OFF: ids of those that the webs do without: the one that the judge is made of. $MORE: a file with more pairs
# judged by eye for the last two stages, lines of a language, two words and 1 or 0, beside those of ../eye. $W/<name>/usual.tsv.gz has to be
# there: lines of a language and a word, the usual words of each language, the most usual ones first.
set -u
W=${W:-/Users/art42/work/notadict-shared}
GOLD=${GOLD:-$W/gold5/pack}
export W GOLD
R=$W/src/research/shared
S=$W/target/release/examples/shared
C=$W/cache-own/full
name=$1
N=$W/$name
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$W/target
SETS=${SETS:-10a,3b,1c}
WORDS=${WORDS:-$W/run/ww.tsv}
ASKED=${ASKED:-$W/run/x9.shown.words.tsv}
shift
mkdir -p "$N"
say() { echo "$(date +%T) $*"; }
die() { say "$* FAILED"; exit 1; }
build() { (cd "$W/src" && cargo build --release -p dict-core --example shared 2>&1 | tail -1) && [ -x "$S" ] || die build; }
# weave <dictionaries> <cache> <log> <knobs>
weave() {
    TELL=1 "$S" weave "$1" "$2" ${4:+--knobs="$4"} > "$3" 2>&1 || { tail -3 "$3"; die "weave $3"; }
    say "$(ls "$2"/web-*.web | wc -l) webs, $(du -ch "$2"/web-*.web | tail -1 | cut -f1), $(grep -c . "$3") lines in $3"
}
# What comes after the webs themselves is done again with those that lack it.
again() { python3 -c 'import json, os, sys; f = sys.argv[1]; d = json.load(open(f)); d["beside"] = False; json.dump(d, open(f + ".new", "w")); os.replace(f + ".new", f)' "$1/webs.json" || die "webs.json of $1"; }
# into <tree> <file>
into() { python3 -c 'import sys, zlib; z = zlib.compressobj(9, zlib.DEFLATED, -15); d = z.compress(open(sys.argv[1], "rb").read()) + z.flush(); open(sys.argv[2], "wb").write(d); print(len(d), "bytes")' "$2" "$W/src/crates/core/src/related/trees/$1.z" || die "trees $1"; }
for step in "$@"; do
    [ -e "$N/done.$step" ] && { say "$step is done already"; continue; }
    say "== $step"
    case $step in
    looks) bash "$R/deep/round.sh" "$name" build dicts words look pairs origins teach second last app || die looks ;;
    webs)
        build
        [ -e "$N/before" ] || { mkdir -p "$N/before" && { [ ! -e "$C/webs.json" ] || mv "$C"/webs.json "$C"/web-*.web "$N/before/"; }; } || die "moving webs"
        weave "$W/own-full" "$C" "$N/webs.log" abroad:0,settle:0
        ;;
    abroad)
        USUAL=$N/usual.tsv.gz bash "$R/elsewhere/round.sh" "$name/abroad" build words sheet teach app || die abroad
        build
        again "$C"
        weave "$W/own-full" "$C" "$N/abroad.log" settle:0
        ;;
    few)
        for s in ${SETS//,/ }; do
            [ -e "$N/few/$s/done" ] && continue
            mkdir -p "$N/few/$s"
            python3 "$R/webs/few.py" "$W/own-full" "$C" "${s%[a-z]}" "${s##*[0-9]}" "$N/few/$s/own" "$N/few/$s/cache" || die "few $s"
            weave "$N/few/$s/own" "$N/few/$s/cache" "$N/few/$s/log" settle:0
            touch "$N/few/$s/done"
        done
        ;;
    settling)
        few=(); for s in ${SETS//,/ }; do few+=("$N/few/$s/cache"); done
        bash "$R/webs/round.sh" "$S" "$GOLD" "$WORDS" "$N/last-two" "$C" "${few[@]}" || die settling
        into 9 "$N/last-two/heads/all.9.txt"
        into 2 "$N/last-two/ways/all.2.txt"
        build
        again "$C"
        weave "$W/own-full" "$C" "$N/settling.log" ""
        ;;
    judge)
        c++ -O3 -std=c++17 "$R/gold.cpp" -o "$N/gold" || die "the judge"
        "$S" shown "$W/own-full" "$C" "$ASKED" "$N/shown.tsv" > "$N/shown.log" 2>&1 || die shown
        python3 "$R/shown.py" "$N/gold" "$GOLD" "$N/shown.tsv" > "$N/shown.txt" && python3 "$R/shown.py" "$N/gold" "$GOLD" "$N/shown.tsv" own > "$N/shown.own.txt" || die "the judge of lists"
        tail -1 "$N/shown.txt"
        python3 "$R/textbook/textbook.py" pairs "$R/textbook/pairs.txt" > "$N/textbook.pairs.tsv" && "$S" paronyms "$C" "$N/textbook.pairs.tsv" "$N/textbook.tsv" && python3 "$R/textbook/textbook.py" judge "$N/textbook.tsv" > "$N/textbook.txt" || die textbook
        cat "$N/textbook.txt" | head -30
        ;;
    *) die "what is $step," ;;
    esac
    touch "$N/done.$step"
    say "end of $step"
done
say "ALL DONE"
