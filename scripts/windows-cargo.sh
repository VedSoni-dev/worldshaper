#!/bin/zsh
# Cargo for the Windows target, in its own target dir (target/windows-x64) so it never blocks the Mac build,
# still queued through cargo-lock.sh. Usage: scripts/windows-cargo.sh check --release -p ws-app
ROOT=${0:A:h:h}; source $ROOT/scripts/windows-env.sh
exec $ROOT/scripts/cargo-lock.sh "$@" --target $WIN_TARGET --target-dir $ROOT/target/windows-x64
