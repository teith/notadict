#!/bin/bash
# Why the lists out of the bought dictionaries are worse in some languages, out of what round.sh has left: how the numbers of the same
# pairs differ between these and the free dictionaries, and where the words that editors name stand. Only numbers and single words are
# printed. why.sh <name of the round>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
sheets=$W/round-$1/1
web=$W/round-$1/own/all
lists=$W/parts/lists-own.tsv.gz
editors=$W/in/editors.tsv.gz
grep -hE "written in another way|marks tell apart|something else each" $web/log.txt | sort -u | cut -c1-140
pairs=ziehen/zug,singen/gesang,fliegen/flug,schloss/schluss,schloss/schließen,springen/sprung,gehen/gang,sprechen/sprache,sprechen/gespräch,haus/häuslich,arbeit/arbeiter,arbeiten/arbeiter,fahren/fahrer,trinken/getränk,ziehen/zwicken,ziehen/zeichnen,ziehen/anziehen,freund/freundlich,freund/freundschaft
echo "== numbers $(date +%T)"
python3 $R/shift.py $sheets/own-all $sheets/free-all $W/in/$1 $editors deu $pairs
python3 $R/shift.py $sheets/own-all $sheets/free-all $W/in/$1 $editors fin,eng,fra,spa,pol,nld
echo "== places $(date +%T)"
python3 $R/gap.py $lists all $web $editors deu,fin,hun,eng,fra 40
echo "== orders $(date +%T)"
python3 $R/orders.py $lists all $web $W/in/$1 $editors deu,eng,fra,spa,pol,nld,fin,hun,ces
python3 $R/orders.py $W/parts/lists-free.tsv.gz all $W/round-$1/free/all $W/in/$1 $editors deu,eng,fra,spa,pol,nld,fin,hun,ces
echo "== words $(date +%T)"
python3 $R/measure.py $lists all $web $editors deu ziehen,schloss,singen,fliegen,gehen,haus,sprechen,freund,arbeit,zahl,fahren,glas,krank,licht,recht,trinken | grep "^  "
