#!/bin/bash
# What goes to the cloud: the dumps of the free dictionaries and the answers on them, in pieces, and of auf's own
# dictionaries nothing but lists of single words and the languages that their files name.
set -u
W=/Users/art42/work/notadict-shared
mkdir -p $W/parts && rm -f $W/parts/*
python3 $W/src/research/shared/lists.py $W/ask-free $W/parts/lists-free.tsv.gz
python3 $W/src/research/shared/lists.py $W/ask-own $W/parts/lists-own.tsv.gz
cd $W && tar cf - dump-free letters-free | split -b 330m - parts/free.tar.
ls -la $W/parts
