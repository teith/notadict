#!/bin/bash
# Teaches the trees of all three steps on the Mac, by the free dictionaries and by those that auf has bought, each with smaller collections
# of them, and measures what comes out. Of all this only the trees leave the Mac: they hold no word.
# [FREE=<folder with the prepared free dictionaries>] [FIRST=<folder in in/ whose trees of the first step are kept>] round.sh <name> [more options of `shared web`]
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
S=$W/target/release/examples/shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
out=$W/round-$1
trees=$W/in/$1
shift
cd $W/src || exit 1
echo "tests $(date +%T)"
cargo test --release -p dict-core --lib related:: 2>&1 | tail -90 | grep -vE " ok$"
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
cargo build --release -p dict-core --example shared 2>&1 | tail -30
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
c++ -O3 -std=c++17 -pthread $R/teach.cpp -o $W/teach || exit 1
rm -rf $out $trees
mkdir -p $out $trees $W/in/lists
for l in akin editors made common halves; do gzip -dc $R/lists/$l.tsv.gz > $W/in/lists/$l.tsv; done
cp $R/lists/*.tsv.gz $W/in/

# web <free|own> <part of the dictionaries> <folder> <languages> [options]
web() {
  local whose=$1 part=$2 to=$3 langs=$4 start=""
  shift 4
  mkdir -p $to
  if [ $whose = free ]; then
    local from="$W/free $W/${FREE:-anew-2}"
    if [ $part = small ]; then cp $W/in/small.tsv $to/all.txt; else cp $W/in/dicts.tsv $to/all.txt; fi
  else
    local from="$W/own $W/cache-own/all"
    [ $part = new ] && start=new
    python3 $R/owndicts.py $W/dump-own $start > $to/all.txt 2> /dev/null
  fi
  case $part in
    0.*) awk -v s=${part#*-} -v q=${part%-*} 'BEGIN { srand(s) } rand() < q' $to/all.txt > $to/dicts.txt ;;
    *) cp $to/all.txt $to/dicts.txt ;;
  esac
  $S web $from $to/dicts.txt $to --langs=$langs --asked=$W/in/words-fold.tsv "$@" > $to/log.txt 2>&1 || tail -3 $to/log.txt
  rm -f $to/*.web
  echo "$whose $part $(date +%T): $(wc -l < $to/dicts.txt) dictionaries, $(cat $to/???.tsv $to/*.top.tsv 2> /dev/null | wc -l) lines, $(tail -2 $to/log.txt | head -1 | cut -c1-70)"
}
seven=deu,fra,pol,fin,eng,spa,nld
eleven=$seven,ces,hun,lat,tur

if [ -n "${FIRST:-}" ]; then
  cp $W/in/$FIRST/*.1.txt $trees/ || exit 1
else
  echo "first step $(date +%T)"
  for part in all 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2 0.06-1 0.06-2; do web free $part $out/1/free-$part $seven "$@"; done
  for part in all 0.5-1 0.25-1 0.25-2 0.12-1 0.12-2 0.06-1 0.06-2; do web own $part $out/1/own-$part $seven "$@"; done
  grep -hE "written in another way|marks tell apart|something else each" $out/1/*-all/log.txt | sort -u | cut -c1-140
  $W/teach first $W/in/lists $R/eye $trees $out/1/free-all $out/1/free-0.* + $out/1/own-all $out/1/own-0.* || exit 1
fi
echo "second step $(date +%T)"
for whose in free own; do web $whose all $out/2/$whose $seven --models=$trees "$@"; done
$W/teach second $W/in/lists $R/eye $trees $out/2/free + $out/2/own || exit 1
echo "order $(date +%T)"
for part in all 0.25-1 0.25-2 0.12-1 0.12-2; do for whose in free own; do web $whose $part $out/3/$whose-$part $eleven --models=$trees "$@"; done; done
$W/teach order $W/in/lists $R/eye $trees $out/3/free-* $out/3/own-* || exit 1
echo "lists $(date +%T)"
for part in all small; do web free $part $out/free/$part $eleven --models=$trees "$@"; done
for part in all new; do web own $part $out/own/$part $eleven --models=$trees "$@"; done
for whose in free own; do bash $R/known.sh $(basename $trees) $whose $(basename $out)/$whose/known "$@"; done
tar czf $W/in/models-$(basename $trees).tar.gz -C $W/in $(basename $trees) && ls -la $trees/*.txt $W/in/models-$(basename $trees).tar.gz | awk '{ print $5, $9 }'
for whose in free own; do
  for folder in $out/$whose/*; do
    part=$(basename $folder)
    echo "== $whose $part"
    langs=$(ls $folder/*.top.tsv | sed 's|.*/||; s|\.top\.tsv||' | paste -sd, -)
    python3 $R/measure.py $W/parts/lists-$whose.tsv.gz ${part/known/all} $folder $W/in/editors.tsv.gz $langs
  done
done
echo "end $(date +%T)"
