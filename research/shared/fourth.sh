#!/bin/bash
# All that is asked of the finished web: out of the files of 0.8.2, in two rounds, what harms it, what it costs.
# fourth.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
all=deu,fra,pol,fin,eng,spa,nld,ces,hun,lat,tur,rus,ita,swe,ell,por
echo "old files $(date +%T)"
LANGS=$all PARTS="all small" bash $R/sheets.sh anew-0 $2-old --models=$W/in/$1
echo "harm $(date +%T)"
bash $R/harm.sh $1 $2-harm
echo "cost $(date +%T)"
bash $R/cost.sh $1 $2
echo "done $(date +%T)"
