#!/bin/bash
# Both ways to teach one after the other: with every dictionary counted, and as if a dozen had been asked. rounds.sh
set -u
R=/Users/art42/work/notadict-shared/src/research/shared
bash $R/round.sh r1 --knobs=few:0,each:0
bash $R/twins.sh r1 r1-twins
bash $R/round.sh r2 --knobs=few:12,each:3
