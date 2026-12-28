#!/bin/bash
# The answers of the app of today on the dictionaries of run2.sh.
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
mkdir -p $W/cache-own/all $W/ask-own
# Files of single dictionaries only (`<id>-<size>.<kind>`), not what each run keeps for itself.
for i in 0 1 2 3; do find $W/cache-own/$i -type f -name '*-*.*' -exec mv {} $W/cache-own/all/ \; ; done
python3 - $W/dump-own $W/run/sets-own.json <<'P'
import json, os, sys
names = [f[:-10] for f in os.listdir(sys.argv[1]) if f.endswith(".meta.json")]
json.dump({"all": None, "new": [n for n in names if n.startswith("new")]}, open(sys.argv[2], "w"))
print(len(names), "dictionaries,", sum(n.startswith("new") for n in names), "of them from new")
P
echo "ask $(date +%T)"
for i in 0 1 2 3 4 5 6 7; do
  $S ask $W/own $W/cache-own/all $W/run/words.tsv $W/ask-own/$i.jsonl.gz --sets=$W/run/sets-own.json --part=$i/8 > $W/ask-own/$i.log 2>&1 &
done
wait
tail -qn1 $W/ask-own/*.log
echo "done $(date +%T)"; du -sh $W/ask-own
