#!/bin/bash
# Why the lists out of the bought dictionaries are worse in some languages: the tests, sheets and lists of these and sheets of the free
# dictionaries with every dictionary counted, and what differs between them. Only numbers and single words are printed.
# why.sh <models: folder in/x> <name>
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
for m in numpy scipy sklearn; do python3 -c "import $m; print('$m', $m.__version__)" 2>/dev/null || echo "$m is not there"; done
which c++ clang++ python3; python3 --version
echo "tests $(date +%T)"
cargo test --release -p dict-core --lib related:: 2>&1 | tail -80 | grep -vE " ok$"
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
echo "sheets $(date +%T)"
export PARTS=all
bash $R/ownsheets.sh $2 --knobs=few:0,each:0
bash $R/sheets.sh anew-2 free-$2 --knobs=few:0,each:0 | cut -c1-150
LANGS=deu,eng,fra,spa,ita,rus,pol,nld,swe,por,lat,ell,ces,tur,hun,fin bash $R/ownsheets.sh $2-lists --knobs=few:0,each:0 --models=$W/in/$1
rm -rf $W/var-own/$2
cp -R $W/own-$2-lists/all $W/var-own/$2
grep -E "written in another way|marks tell apart|something else each" $W/var-own/$2/log.txt | tail -48 | sort -u | cut -c1-140
echo "differences $(date +%T)"
pairs=ziehen/zug,singen/gesang,fliegen/flug,schloss/schluss,schloss/schließen,springen/sprung,gehen/gang,sprechen/sprache,sprechen/gespräch,haus/häuslich,arbeit/arbeiter,arbeiten/arbeiter,fahren/fahrer,trinken/getränk,ziehen/zwicken,ziehen/zeichnen,ziehen/anziehen,freund/freundlich,freund/freundschaft
python3 $R/shift.py $W/own-$2/all $W/free-$2/all $W/in/$1 $W/in/editors.tsv.gz deu $pairs
python3 $R/shift.py $W/own-$2/all $W/free-$2/all $W/in/$1 $W/in/editors.tsv.gz fin,eng,fra,spa,pol,nld
echo "lists $(date +%T)"
python3 $R/variants.py $W/parts/lists-own.tsv.gz all $W/in/editors.tsv.gz deu,eng,fra,spa,pol,fin,hun,ces "" $W/var-own/few0each0 $W/var-own/$2
python3 $R/gap.py $W/parts/lists-own.tsv.gz all $W/var-own/$2 $W/in/editors.tsv.gz deu,fin,hun,eng,fra 40
python3 $R/measure.py $W/parts/lists-own.tsv.gz all $W/var-own/$2 $W/in/editors.tsv.gz deu ziehen,schloss,singen,fliegen,gehen,haus,sprechen,freund,arbeit,zahl,fahren,glas,krank,licht,recht,trinken | grep "^  "
python3 $R/measure.py $W/parts/lists-own.tsv.gz all $W/var-own/$2 $W/in/editors.tsv.gz fin,hun | grep -v "hard"
echo "end $(date +%T)"
