#!/bin/bash
# The dictionaries that auf has bought for himself: what they know and what the app of today answers.
# Reads lutradict-dicts, writes only into notadict-shared. Can be started again: what is done is left out.
set -u
W=/Users/art42/work/notadict-shared
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$W/target
cd $W/src || exit 1
[ -d $W/own ] || python3 research/shared/own.py /Users/art42/work/lutradict-dicts $W/own 500 new mega > $W/own.log
tail -1 $W/own.log
cargo build --release -p dict-core --example shared 2>&1 | tail -3
S=$W/target/release/examples/shared
[ -x $S ] || exit 1
free() { df -g $W | awk 'NR==2{print $4}'; }
echo "dump $(date +%T), $(free) GB free"
pids=""
for i in 0 1 2 3; do
  mkdir -p $W/cache-own/$i
  $S dump $W/own $W/cache-own/$i $W/dump-own --part=$i/4 > $W/dump-own.$i.log 2>&1 &
  pids="$pids $!"
done
# Room for the download that is running is worth more than this run.
while kill -0 $pids 2>/dev/null; do
  if [ "$(free)" -lt 10 ]; then echo "stopped, $(free) GB free"; kill $pids; break; fi
  sleep 15
done
wait
echo "dumped $(date +%T): $(ls $W/dump-own/*.meta.json | wc -l) dictionaries written, $(cat $W/dump-own.*.log | grep -c '^==') tried, $(free) GB free"
du -sh $W/dump-own $W/cache-own
