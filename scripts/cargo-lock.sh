#!/bin/zsh
# At most 2 cargo jobs at once, one shared target dir. Usage: scripts/cargo-lock.sh build --release ...
source ~/.cargo/env
ROOT=${0:A:h:h}; cd $ROOT; export CARGO_TARGET_DIR=$ROOT/target
mkdir -p $ROOT/.locks
while true; do for i in 1 2; do L=$ROOT/.locks/cargo$i
  if mkdir $L 2>/dev/null; then echo $$ > $L/pid; trap "rm -rf $L" EXIT INT TERM
    cargo "$@"; exit $?; fi
  P=$(cat $L/pid 2>/dev/null); [[ -n $P ]] && ! kill -0 $P 2>/dev/null && rm -rf $L
done; sleep 1; done
