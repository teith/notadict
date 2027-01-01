#!/bin/bash
# What words come from, out of the English Wiktionary: reads 2.5 GB from the net and keeps 450 MB of it. Ten minutes on four cores, 5 GB of memory.
#
# round.sh <folder> [<python>]: <folder>/pack for ../gold.cpp, <folder>/abroad for ../abroad/judge.cpp, <folder>/made for ../nest. What is there already is
# not made again. <python> needs orjson and wordfreq.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); W=$(mkdir -p "$1" && cd "$1" && pwd); P=${2:-python3}
DUMP=${DUMP:-https://huggingface.co/datasets/DataDock/wiktextract/resolve/main/2026-10-01.jsonl.gz}
# Languages with enough words to judge by, and those in which only ancestors are asked for, for relatives of different languages.
LANGS=af,ar,az,be,bg,bn,bo,br,ca,cs,cy,da,de,el,en,eo,es,et,eu,fa,fi,fr,ga,gd,gl,grc,gsw,gu,he,hi,hu,hy,id,is,it,ja,ka,kk,km,kn,ko,la,lo,lt,lv,mk,ml,mn,mr,ms,mt,my,nb,ne,nl,nn,oc,pa,pl,pt,ro,ru,sa,sh,si,sk,sl,sq,sv,sw,ta,te,th,tk,tl,tr,uk,ur,uz,vi,vls,wa,yi,zh
MORE=ae,ang,arc,ast,co,csb,cu,cv,dsb,dum,enm,fo,frm,fro,frp,frr,fur,fy,gmh,gml,goh,got,haw,hsb,ia,jv,ksh,ku,ky,lb,li,lij,lmo,mi,mwl,nap,nds,non,nrf,odt,ofs,orv,osx,pap,pcd,pdt,pms,pro,ps,rm,rup,scn,sco,se,sga,su,tg,ug,vec,yo
[ -x "$W/origins" ] || ${CXX:-c++} -O2 -std=c++20 -pthread "$here/origins.cpp" -o "$W/origins"
if [ ! -s "$W/silent.3.gz" ]; then
  # Each line goes to one of four readers. Nothing else of the dump is kept.
  curl -sL --retry 8 "$DUMP" | gzip -dc | split -n r/4 -d -a 1 --filter="$P $here/extract.py $W \${FILE#x}" -
fi
if [ ! -s "$W/silent.gz" ]; then
  mkdir -p "$W/raw"; for i in 0 1 2 3; do "$P" "$here/parents.py" "$W" $i 4 & done; wait
fi
packed() { rm -rf "$W/$2"; mkdir -p "$W/$2"; for f in "$W/$1"/*; do gzip -c "$f" > "$W/$2/$(basename "$f").gz"; done; rm -r "$W/$1"; }
[ -d "$W/pack" ] || { "$W/origins" "$W" $LANGS; packed gold pack; }
[ -d "$W/abroad" ] || "$W/origins" "$W" $LANGS,$MORE abroad
if [ ! -d "$W/made.packed" ]; then "$W/origins" "$W" $LANGS made; packed made made.packed; fi
