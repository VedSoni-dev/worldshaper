#!/bin/zsh
# Cross-builds the game for Windows 10/11 x64 on this Mac and packs dist/Worldshaper-windows-x64.zip:
# Worldshaper.exe (icon, version info, no console window) and a short README. Notes: docs/build/windows.md.
#   scripts/windows-build.sh             dist profile (LTO, stripped); the build folder is deleted afterwards
#   scripts/windows-build.sh --release   the quicker release profile
#   scripts/windows-build.sh --keep      keep target/windows-x64 for the next build (about 2 GB)
# WS_SRC=<dir> builds a copy of the sources instead of this tree (a snapshot taken while other work goes on here).
# One-time setup:  rustup target add x86_64-pc-windows-gnu  &&  brew install mingw-w64
set -e
ROOT=${0:A:h:h}; cd $ROOT
source ~/.cargo/env 2>/dev/null || true
source scripts/windows-env.sh
PROFILE=dist; KEEP=0
for a in "$@"; do case $a in --release) PROFILE=release;; --keep) KEEP=1;; *) echo "unknown option $a"; exit 2;; esac; done
rustup target list --installed | grep -qx $WIN_TARGET || { echo "windows-build: run  rustup target add $WIN_TARGET"; exit 1; }
for t in gcc windres objdump; do command -v x86_64-w64-mingw32-$t > /dev/null || { echo "windows-build: x86_64-w64-mingw32-$t is missing; run  brew install mingw-w64"; exit 1; }; done

SRC=${WS_SRC:-$ROOT}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' $SRC/Cargo.toml | head -1)
TDIR=$ROOT/target/windows-x64
RES=$TDIR/resources; rm -rf $RES; mkdir -p $RES

# Icon: drawn in code by the Mac binary (the same pictures as the .app), packed into one .ico.
MAC=$ROOT/target/release/worldshaper
icons() { [[ -x $MAC ]] && $MAC icon --out $RES/icons > /dev/null 2>&1 && [[ -f $RES/icons/Creation.iconset/icon_256x256.png ]] }
icons || { scripts/cargo-lock.sh build --release --manifest-path $SRC/Cargo.toml -p ws-app; icons || { echo "windows-build: $MAC icon did not write the icons"; exit 1; } }
for kind in Worldshaper World Creation; do
  S=$RES/icons/$kind.iconset
  sips -z 48 48 $S/icon_128x128.png --out $S/icon_48x48.png > /dev/null
  /usr/bin/python3 -I scripts/windows-ico.py $RES/$kind.ico $S/icon_16x16.png $S/icon_32x32.png $S/icon_48x48.png $S/icon_32x32@2x.png $S/icon_128x128.png $S/icon_256x256.png
done

# Manifest: Windows 10/11, per-monitor DPI, long paths, UTF-8, themed file dialogs.
cat > $RES/worldshaper.manifest <<XML
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="app.worldshaper" version="$VERSION.0" processorArchitecture="amd64"/>
  <description>Worldshaper</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
  </windowsSettings></application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>
XML
V4=${VERSION//./,},0
cat > $RES/worldshaper.rc <<RC
#pragma code_page(65001)
1 ICON "Worldshaper.ico"
2 ICON "World.ico"
3 ICON "Creation.ico"
1 24 "worldshaper.manifest"
1 VERSIONINFO
FILEVERSION $V4
PRODUCTVERSION $V4
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "Worldshaper"
      VALUE "FileDescription", "Worldshaper"
      VALUE "FileVersion", "$VERSION"
      VALUE "ProductVersion", "$VERSION"
      VALUE "InternalName", "worldshaper"
      VALUE "OriginalFilename", "Worldshaper.exe"
      VALUE "LegalCopyright", "Worldshaper (working title)"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
RC
(cd $RES && x86_64-w64-mingw32-windres -O coff worldshaper.rc -o worldshaper.res.o)

# -mwindows: a window program, so no console window opens behind the game (platform_windows.rs borrows the
# terminal when there is one). The resource object carries the icon, the manifest and the version.
# --stack: the main thread gets 8 MB like on macOS (the Windows default is 1 MB).
PARGS=(--profile dist); [[ $PROFILE == release ]] && PARGS=(--release)
scripts/cargo-lock.sh rustc $PARGS --manifest-path $SRC/Cargo.toml -p ws-app --bin worldshaper --target $WIN_TARGET --target-dir $TDIR -- -C link-arg=$RES/worldshaper.res.o -C link-arg=-mwindows -C link-arg=-Wl,--stack,8388608
EXE=$TDIR/$WIN_TARGET/$PROFILE/worldshaper.exe
[[ -f $EXE ]] || { echo "windows-build: $EXE was not produced"; exit 1; }

# The .exe must stand alone: only DLLs that every Windows 10/11 has.
DLLS=$(x86_64-w64-mingw32-objdump -p $EXE | sed -n 's/.*DLL Name: //p' | sort -fu)
BAD=$(echo $DLLS | grep -iE '^(libgcc|libstdc|libwinpthread|libssp|vulkan-1|dxcompiler|dxil)' || true)
[[ -z $BAD ]] || { echo "windows-build: the .exe needs DLLs that Windows does not ship:"; echo $BAD; exit 1; }
x86_64-w64-mingw32-objdump -p $EXE | grep -q 'Subsystem.*(Windows GUI)' || { echo "windows-build: the .exe is not a window program"; exit 1; }
x86_64-w64-mingw32-objdump -h $EXE | grep -q '\.rsrc' || { echo "windows-build: the .exe has no icon resource"; exit 1; }

OUT=$ROOT/dist/Worldshaper-windows-x64; ZIP=$OUT.zip
rm -rf $OUT $ZIP; mkdir -p $OUT
cp $EXE $OUT/Worldshaper.exe
[[ $PROFILE == release ]] && x86_64-w64-mingw32-strip $OUT/Worldshaper.exe
sed "s/@VERSION@/$VERSION/" scripts/windows-readme.txt | sed $'s/$/\r/' > $OUT/README.txt
(cd $ROOT/dist && zip -q -r -X ${ZIP:t} ${OUT:t})
unzip -tq $ZIP > /dev/null
echo "$ZIP ($(du -sh $ZIP | cut -f1); Worldshaper.exe $(du -sh $OUT/Worldshaper.exe | cut -f1), $PROFILE build, version $VERSION)"
echo "DLLs: ${(j:, :)${(f)DLLS}}"
echo "build folder: $(du -sh $TDIR | cut -f1)"
rm -rf $OUT
if [[ $KEEP == 0 ]]; then rm -rf $TDIR; echo "build folder removed (use --keep to keep it)"; fi
echo "Compiled on a Mac and never started on Windows: treat it as untested."
