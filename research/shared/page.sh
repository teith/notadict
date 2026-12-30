#!/bin/bash
# The lists as a reader would get them: out of the files that the app makes already, with the trees that would go with the app.
# page.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
S=$W/target/release/examples/shared
out=$W/$2
mkdir -p $out/all $W/in/$1-app
cp $W/in/$1/all.*.txt $W/in/$1-app/
cp $W/in/dicts.tsv $out/all/dicts.txt
$S web $W/free $W/anew-0 $out/all/dicts.txt $out/all --langs=deu,eng,fra,spa,ita,pol,ces,rus,nld,swe,fin,hun,ell,lat,tur,por --asked=$W/in/words-fold.tsv --models=$W/in/$1-app --why > $out/all/log.txt 2>&1
tail -2 $out/all/log.txt | cut -c1-200
rm -f $out/all/*.web
tar cf - -C $W $2/all | gzip -3 > $W/parts/$2.tgz
ls -la $W/parts/$2.tgz
