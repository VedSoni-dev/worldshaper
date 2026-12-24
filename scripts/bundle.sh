#!/bin/zsh
# Builds dist/Worldshaper.app: binary, Info.plist with the .world and .wscreation document types,
# icons drawn by the game itself, ad-hoc code signature.
#   scripts/bundle.sh            build the release binary, then bundle
#   scripts/bundle.sh --dist     build with the slower, smaller `dist` profile (LTO, stripped)
#   scripts/bundle.sh --no-build bundle the binary that is already built
set -e
ROOT=${0:A:h:h}; cd $ROOT
PROFILE=release; BUILD=1
for a in "$@"; do case $a in --dist) PROFILE=dist;; --no-build) BUILD=0;; *) echo "unknown option $a"; exit 2;; esac; done
if [[ $BUILD == 1 ]]; then
  if [[ $PROFILE == release ]]; then scripts/cargo-lock.sh build --release -p ws-app
  else scripts/cargo-lock.sh build --profile dist -p ws-app; fi
fi
BIN=$ROOT/target/$PROFILE/worldshaper
[[ -x $BIN ]] || { echo "bundle: $BIN is missing; build first"; exit 1; }
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP=$ROOT/dist/Worldshaper.app
TMP=$(mktemp -d); trap "rm -rf $TMP" EXIT

rm -rf $APP
mkdir -p $APP/Contents/MacOS $APP/Contents/Resources
cp $BIN $APP/Contents/MacOS/worldshaper
[[ $PROFILE == release ]] && strip -x $APP/Contents/MacOS/worldshaper 2>/dev/null || true

# Icons: drawn in code by the binary, packed by iconutil.
$BIN icon --out $TMP/icons > /dev/null
for n in Worldshaper World Creation; do iconutil -c icns $TMP/icons/$n.iconset -o $APP/Contents/Resources/$n.icns; done

printf 'APPL????' > $APP/Contents/PkgInfo
cat > $APP/Contents/Info.plist <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Worldshaper</string>
  <key>CFBundleDisplayName</key><string>Worldshaper</string>
  <key>CFBundleIdentifier</key><string>app.worldshaper</string>
  <key>CFBundleExecutable</key><string>worldshaper</string>
  <key>CFBundleIconFile</key><string>Worldshaper</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSArchitecturePriority</key><array><string>arm64</string></array>
  <key>LSApplicationCategoryType</key><string>public.app-category.simulation-games</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSHumanReadableCopyright</key><string>Worldshaper (working title)</string>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>app.worldshaper.world</string>
      <key>UTTypeDescription</key><string>Worldshaper World</string>
      <key>UTTypeIconFile</key><string>World</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>world</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>app.worldshaper.creation</string>
      <key>UTTypeDescription</key><string>Worldshaper Creation</string>
      <key>UTTypeIconFile</key><string>Creation</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>wscreation</string></array></dict>
    </dict>
  </array>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Worldshaper World</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>CFBundleTypeIconFile</key><string>World</string>
      <key>LSItemContentTypes</key><array><string>app.worldshaper.world</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Worldshaper Creation</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>CFBundleTypeIconFile</key><string>Creation</string>
      <key>LSItemContentTypes</key><array><string>app.worldshaper.creation</string></array>
    </dict>
  </array>
</dict>
</plist>
PLIST
plutil -lint $APP/Contents/Info.plist > /dev/null

# Ad-hoc signature: required for an arm64 binary to launch; not notarised.
codesign --force --sign - --timestamp=none $APP
codesign --verify --strict $APP
echo "$APP ($(du -sh $APP | cut -f1), $PROFILE build, version $VERSION, ad-hoc signed)"
