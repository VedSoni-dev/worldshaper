#!/bin/zsh
# At most 1 game instance, first come first served. Usage: scripts/game-lock.sh <worldshaper args>   (GAME_TIMEOUT secs, default 600)
setopt null_glob; zmodload zsh/datetime
ROOT=${0:A:h:h}; cd $ROOT; mkdir -p .locks/gameq; L=.locks/game; T=.locks/gameq/$(printf "%015d" ${$(( EPOCHREALTIME * 1000 ))%.*}).$$
touch $T; trap "rm -f $T" EXIT INT TERM
while true; do
  F=""; for q in .locks/gameq/*; do if kill -0 ${q##*.} 2>/dev/null; then F=$q; break; else rm -f $q; fi; done
  if [[ $F = $T ]]; then mkdir $L 2>/dev/null && break; P=$(cat $L/pid 2>/dev/null); [[ -n $P ]] && ! kill -0 $P 2>/dev/null && rm -rf $L; fi
  sleep 1
done
echo $$ > $L/pid; rm -f $T; trap "rm -rf $L" EXIT INT TERM
BIN=${WS_BIN:-target/release/worldshaper}
$BIN "$@" & G=$!; ( sleep ${GAME_TIMEOUT:-600}; kill $G 2>/dev/null ) & W=$!
wait $G; R=$?; kill $W 2>/dev/null; exit $R
