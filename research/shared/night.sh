#!/bin/bash
# Everything in one go, for a Mac that is left alone: teaches the trees, looks why some languages are weaker, tries other limits, then makes all
# lists and tells the costs. Each part writes to run/<name>-<part>.log. night.sh <name of the models> [<first part>]
set -u
W=/Users/art42/work/notadict-shared
R=$W/src/research/shared
x=$1
from=${2:-round}
part() {
  local name=$1
  shift
  [ $name = $from ] && from=""
  [ -z "$from" ] || return 0
  echo "$name $(date +%T), $(df -g $W | awk 'NR == 2 { print $4 }') GB free"
  bash "$@" > $W/run/$x-$name.log 2>&1
  local code=$?
  echo "$name $(date +%T): $code"
  return $code
}
part round $R/round.sh $x || exit 1
part why $R/why.sh $x
part limits $R/variants.sh $x $x-limits own deu,fin,hun,eng,fra,ces kins:16 crowd:100,beside:100
part twins $R/twins.sh $x $x-twins
part last $R/last.sh $x $x-last
echo "night over $(date +%T)"
