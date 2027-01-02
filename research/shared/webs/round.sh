#!/bin/bash
# Teaches the last two stages on webs as they are, see README.md.
#
# round.sh <shared> <gold> <words> <out> <cache> [<cache> …]: the program for trials, the packs of ../origins, lines of a language and a word, and caches
# with webs that were made with the knob settle:0, the one of all dictionaries first. What is there already is not made again. $MORE: a file with more
# pairs judged by eye, like those that ../eye/pairs.py prints.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); S=$1 G=$2 WORDS=$3 O=$4; shift 4; CACHES=("$@")
mkdir -p "$O/webs"
[ -x "$O/teach" ] || ${CXX:-c++} -O3 -std=c++20 -pthread "$here/teach.cpp" -o "$O/teach"
all() { local s=; for i in "${!CACHES[@]}"; do s+=,$O/$1.$i; done; echo "${s#,}"; }
python3 "$here/../eye/pairs.py" | cat - ${MORE:+"$MORE"} > "$O/eye.tsv"
for i in "${!CACHES[@]}"; do [ -s "$O/h.$i.x" ] || "$S" heads "${CACHES[$i]}" --asked=2000 --pairs="$O/eye.tsv" --out="$O/h.$i" > "$O/h.$i.log"; done
[ -s "$O/heads/all.9.txt" ] || "$O/teach" heads "$G" "$(all h)" "$O/heads" > "$O/heads.txt"
for i in "${!CACHES[@]}"; do
  if [ ! -s "$O/w.$i.x" ]; then
    rm -rf "$O/webs/$i"; mkdir -p "$O/webs/$i"
    "$S" heads "${CACHES[$i]}" --trees="$O/heads/folds" --to="$O/webs/$i" > "$O/webs/$i.log"
    "$S" ways "$O/webs/$i" "$WORDS" "$O/w.$i" --pairs="$O/eye.tsv" > "$O/w.$i.log"
  fi
done
[ -s "$O/ways/all.2.txt" ] || "$O/teach" ways "$G" "$(all w)" "$O/ways" > "$O/ways.txt"
