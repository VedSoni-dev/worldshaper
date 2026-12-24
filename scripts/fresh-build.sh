#!/bin/zsh
# Waits until the shared tree builds, then runs a short bot check and installs the app. Used while agents are editing.
setopt null_glob; ROOT=${0:A:h:h}; cd $ROOT; OUT=${1:-shots/fresh}; mkdir -p $OUT; rm -f $OUT/*.png
for n in {1..80}; do
  if scripts/cargo-lock.sh build --release -p ws-app > /tmp/fresh.txt 2>&1; then
    cp target/release/worldshaper /tmp/ws_fresh_bin
    cat > $OUT/s.txt <<'S'
size 1920 1080
world home
wait 7
shot 01_home
world classic
ui play
wait_playing 60
wait 3
shot 02_spawn
key W down
wait 6
key W up
shot 03_walk
tap H
wait 1.5
shot 04_book
tap Escape
tap E
wait 1.5
shot 05_pack
tap Escape
cmd time 12000
wait 3
shot 06_dusk
quit
S
    WS_BIN=/tmp/ws_fresh_bin GAME_TIMEOUT=200 scripts/game-lock.sh bot --script $OUT/s.txt --shots $OUT > $OUT/log.txt 2>&1; R=$?
    tail -5 $OUT/log.txt; echo "BUILT after $n tries, bot exit $R"
    if [ $R = 0 ]; then git add -A; git commit -qm "Verified build" ; git tag -f good >/dev/null; scripts/bundle.sh --no-build | tail -1; pgrep -x worldshaper >/dev/null || { rm -rf /Applications/Worldshaper.app; cp -R dist/Worldshaper.app /Applications/; echo INSTALLED; }; fi
    exit 0
  fi; grep -E "^error" /tmp/fresh.txt | head -2; perl -e 'select(undef,undef,undef,75)'
done; echo "never built"
