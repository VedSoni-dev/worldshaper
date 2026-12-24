# Sourced by scripts/windows-build.sh and scripts/windows-cargo.sh: the cross toolchain for x86_64-pc-windows-gnu.
export WIN_TARGET=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
# No incremental cache for the cross build: it is the bulk of the disk use and this build is rarely repeated.
export CARGO_INCREMENTAL=0
