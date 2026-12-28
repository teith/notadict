#!/bin/bash
# The web out of the dictionaries that auf has bought, from the files of run2.sh, beside the answers of the app on them. Everything stays on
# the Mac, only numbers and the lists of a few words are printed. ownweb.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
R=$W/src/research/shared
# Lines of the lists were broken by words with ends of lines in them.
python3 $R/lists.py $W/ask-own $W/parts/lists-own.tsv.gz
for which in all new; do
  out=$W/$2/$which
  mkdir -p $out
  start=""; [ $which = new ] && start=new
  python3 $R/owndicts.py $W/dump-own $start > $out/dicts.txt
  /usr/bin/time -l $S web $W/own $W/cache-own/all $out/dicts.txt $out --langs=deu,eng,fra,spa,ita,rus,pol,nld,swe,por,lat,ell,ces,tur,hun,fin --asked=$W/in/words-fold.tsv --models=$W/in/$1 > $out/log.txt 2>&1
  echo "== $which: $(wc -l < $out/dicts.txt) dictionaries"
  grep -E "are missing|first round|words are joined|a file of|real|maximum resident" $out/log.txt | tail -60
  langs=$(ls $out/*.top.tsv | sed 's|.*/||; s|\.top\.tsv||' | paste -sd, -)
  words=""; [ $which = all ] && words=ziehen,singen,schloss,strong,repel,recevoir
  python3 $R/measure.py $W/parts/lists-own.tsv.gz $which $out $W/in/editors.tsv.gz $langs $words
  words=""; [ $which = all ] && words=zug,umzug,schloss,strong,feed,voir
  python3 $R/meaning.py $W/parts/lists-own.tsv.gz $which $out $W/in/thesauri.tsv.gz $langs $words
done
