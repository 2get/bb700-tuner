#!/bin/zsh
# BB700 Tuner.app を作る。
#   --install    /Applications に入れて起動する
#   --universal  Apple シリコンと Intel の両方で動くものを作る(rustup で両方の target が必要)
set -euo pipefail
cd "${0:A:h}"
ID=io.github.2get.bb700-tuner
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="target/BB700 Tuner.app"
DEST="/Applications/BB700 Tuner.app"

INSTALL= UNIVERSAL=
for a in "$@"; do
  case "$a" in
    --install) INSTALL=1 ;;
    --universal) UNIVERSAL=1 ;;
    *) echo "不明なオプション: $a" >&2; exit 1 ;;
  esac
done

export MACOSX_DEPLOYMENT_TARGET=13.0
if [[ -n "$UNIVERSAL" ]]; then
  cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
  BIN=target/bb700-tuner-universal
  lipo -create -output "$BIN" target/{aarch64,x86_64}-apple-darwin/release/bb700-tuner
else
  cargo build --release --locked
  BIN=target/release/bb700-tuner
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/bb700-tuner"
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

[[ -n "$INSTALL" ]] || exit 0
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
