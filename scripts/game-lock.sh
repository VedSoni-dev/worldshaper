#!/bin/zsh
# At most 1 game instance. Usage: scripts/game-lock.sh <worldshaper args>   (GAME_TIMEOUT secs, default 600)
ROOT=${0:A:h:h}; cd $ROOT; mkdir -p .locks; L=.locks/game
while ! mkdir $L 2>/dev/null; do P=$(cat $L/pid 2>/dev/null); [[ -n $P ]] && ! kill -0 $P 2>/dev/null && rm -rf $L; sleep 1; done
echo $$ > $L/pid; trap "rm -rf $L" EXIT INT TERM
BIN=${WS_BIN:-target/release/worldshaper}
$BIN "$@" & G=$!; ( sleep ${GAME_TIMEOUT:-600}; kill $G 2>/dev/null ) & W=$!
wait $G; R=$?; kill $W 2>/dev/null; exit $R
