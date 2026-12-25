#!/bin/zsh
# BB700 Tuner.app を作る。--install を付けると /Applications に入れて起動する。
set -euo pipefail
cd "${0:A:h}"
ID=io.github.2get.bb700-tuner
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="target/BB700 Tuner.app"
DEST="/Applications/BB700 Tuner.app"

cargo build --release --locked
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/bb700-tuner "$APP/Contents/MacOS/"
cp assets/AppIcon.icns "$APP/Contents/Resources/"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$ID</string>
<key>CFBundleName</key><string>BB700 Tuner</string>
<key>CFBundleExecutable</key><string>bb700-tuner</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>CFBundleDevelopmentRegion</key><string>ja</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP"
echo "作成しました: $PWD/$APP"

[[ "${1:-}" == --install ]] || exit 0
cdhash() { codesign -dvvv "$1" 2>&1 | sed -n 's/^CDHash=//p'; }
pkill -f "^$DEST/Contents/MacOS/bb700-tuner\$" && sleep 1 || true
# 中身が変わると以前の許可は効かなくなるので、消して許可し直せるようにする
if [[ -d "$DEST" && "$(cdhash "$DEST")" != "$(cdhash "$APP")" ]]; then
  tccutil reset Accessibility "$ID" >/dev/null || true
fi
rm -rf "$DEST"
ditto "$APP" "$DEST"
open "$DEST"
echo "インストールしました: $DEST"
