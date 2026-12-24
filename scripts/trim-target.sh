#!/bin/zsh
# Deletes stale build outputs of our own crates (not dependencies) older than N minutes (default 40). Holds both cargo locks meanwhile.
ROOT=${0:A:h:h}; cd $ROOT; AGE=${1:-40}; mkdir -p .locks
for i in 1 2; do until mkdir .locks/cargo$i 2>/dev/null; do P=$(cat .locks/cargo$i/pid 2>/dev/null); [[ -n $P ]] && ! kill -0 $P 2>/dev/null && rm -rf .locks/cargo$i; sleep 0.3; done; echo $$ > .locks/cargo$i/pid; done
trap "rm -rf .locks/cargo1 .locks/cargo2" EXIT INT TERM
find target/release/incremental -mindepth 1 -maxdepth 1 -type d -mmin +$AGE -exec rm -rf {} + 2>/dev/null
find target/release/build/ws-* target/release/build/worldshaper* -mindepth 1 -maxdepth 1 -type d -mmin +$AGE -exec rm -rf {} + 2>/dev/null
du -sh target; df -h /System/Volumes/Data | tail -1 | awk '{print $4" free"}'
