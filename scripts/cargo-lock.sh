#!/bin/zsh
# At most 2 cargo builds at once, one shared target dir. `run` and `test` compile under a build lock, then execute under one of 4 run locks,
# so a long simulation never blocks compiling. Usage: scripts/cargo-lock.sh build --release -p ws-sim
source ~/.cargo/env
ROOT=${0:A:h:h}; cd $ROOT; export CARGO_TARGET_DIR=$ROOT/target; mkdir -p $ROOT/.locks
HELD=""; trap '[[ -n $HELD ]] && rm -rf $HELD' EXIT INT TERM
take() { # name count
  while true; do for i in {1..$2}; do local L=$ROOT/.locks/$1$i
    if mkdir $L 2>/dev/null; then echo $$ > $L/pid; HELD=$L; return; fi
    local P=$(cat $L/pid 2>/dev/null); [[ -n $P ]] && ! kill -0 $P 2>/dev/null && rm -rf $L
  done; sleep 0.7; done }
give() { rm -rf $HELD; HELD=""; }
if [[ $1 != run && $1 != test ]]; then take cargo 2; cargo "$@"; R=$?; give; exit $R; fi
MODE=$1; shift; C=(); A=(); S=0; for a in "$@"; do if [[ $S == 0 && $a == -- ]]; then S=1; elif [[ $S == 0 ]]; then C+=("$a"); else A+=("$a"); fi; done
J=$(mktemp); take cargo 2
if [[ $MODE == run ]]; then cargo build "${C[@]}" --message-format=json-render-diagnostics > $J; else cargo test "${C[@]}" --no-run --message-format=json-render-diagnostics > $J; fi; R=$?; give
[[ $R != 0 ]] && { rm -f $J; exit $R; }
# name filter: a bare word after `test` that is not an option value
F=(); if [[ $MODE == test ]]; then P=""; for a in "${C[@]}"; do case $P in -p|--package|--test|--example|--bin|--features|--profile|--target) P=""; continue;; esac; [[ $a == -* ]] || F+=("$a"); P=$a; done; fi
BINS=("${(@f)$(python3 - $J $MODE <<'P'
import sys,json,os,shutil
out=[]
for l in open(sys.argv[1]):
    if not l.startswith('{'): continue
    m=json.loads(l)
    if m.get('reason')=='compiler-artifact' and m.get('executable') and (sys.argv[2]=='run' or m['profile']['test']): out.append((m['executable'],os.path.dirname(m['manifest_path'])))
if sys.argv[2]=='run': out=out[-1:]
for e,d in out: print(e+'\t'+d)
P
)}"); rm -f $J
take run 4; R=0
for b in $BINS; do E=${b%%$'\t'*}; D=${b##*$'\t'}; [[ -x $E ]] || continue
  X=$(mktemp -d)/${E:t}; ln $E $X 2>/dev/null || cp $E $X   # survives a rebuild of the same binary
  if [[ $MODE == run ]]; then CARGO_MANIFEST_DIR=$D $X "${A[@]}"; r=$?; else echo "     Running ${E:t}"; (cd $D; CARGO_MANIFEST_DIR=$D $X "${F[@]}" "${A[@]}"); r=$?; fi
  rm -rf ${X:h}; [[ $r != 0 ]] && R=$r; done
give; exit $R
