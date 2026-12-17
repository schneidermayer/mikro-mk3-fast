#!/bin/bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [[ "$(uname -s)" != Darwin || "$(uname -m)" != arm64 ]]; then
  echo "Build Mikro MK3 Fast on an Apple Silicon Mac (arm64)." >&2
  exit 1
fi

for tool in cargo swiftc codesign ditto plutil; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing $tool. Install Rust and Apple's Xcode Command Line Tools." >&2
    exit 1
  fi
done

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Expected a semantic version in Cargo.toml's workspace.package section." >&2
  exit 1
fi

APP_VERSION="$(git describe --tags --long --match 'v[0-9]*' 2>/dev/null | sed -E 's/^v//; s/-g[0-9a-f]+$//' || true)"
if [[ -z "$APP_VERSION" ]]; then
  APP_VERSION="0.0-$(git rev-list --count HEAD 2>/dev/null || echo 0)"
fi

APP="$ROOT/dist/Mikro MK3 Fast.app"
ARCHIVE="$ROOT/dist/Mikro-MK3-Fast-$APP_VERSION-macOS-arm64.zip"
SIGNING_IDENTITY="${SIGNING_IDENTITY:--}"
NOTARY_PROFILE="${NOTARY_PROFILE:-}"
if [[ -n "$NOTARY_PROFILE" && "$SIGNING_IDENTITY" == - ]]; then
  echo "Notarization requires SIGNING_IDENTITY to name a Developer ID certificate." >&2
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=14.0

cargo build --release --locked

if [[ ! -f macos/AppIcon.icns ]]; then
  echo "Missing macos/AppIcon.icns." >&2
  exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
swiftc -O -parse-as-library -module-name MikroMK3Fast \
  -target arm64-apple-macosx14.0 \
  macos/*.swift -framework SwiftUI -framework AppKit \
  -o "$APP/Contents/MacOS/Mikro MK3 Fast"

cp target/release/driver "$APP/Contents/MacOS/mikro-driver"
cp macos/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp LICENSE "$APP/Contents/Resources/LICENSE"
cat > "$APP/Contents/Resources/CREDITS.txt" <<'CREDITS'
Mikro MK3 Fast by Hannes Schneidermayer
https://github.com/schneidermayer/mikro-mk3-fast

Built on the MIT-licensed Maschine Mikro MK3 driver by r00tman (Viktor Rudnev).
https://github.com/r00tman/maschine-mikro-mk3-driver

See LICENSE for the full license.
CREDITS

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Mikro MK3 Fast</string>
  <key>CFBundleDisplayName</key><string>Mikro MK3 Fast</string>
  <key>CFBundleExecutable</key><string>Mikro MK3 Fast</string>
  <key>CFBundleIdentifier</key><string>com.schneidermayer.mikro-midi</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$APP_VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

plutil -lint "$APP/Contents/Info.plist"
SIGN_FLAGS=(--force --sign "$SIGNING_IDENTITY")
if [[ "$SIGNING_IDENTITY" == - ]]; then
  SIGN_FLAGS+=(--timestamp=none)
else
  SIGN_FLAGS+=(--options runtime --timestamp)
fi
for target in "$APP/Contents/MacOS/mikro-driver" "$APP"; do
  codesign "${SIGN_FLAGS[@]}" "$target"
done
codesign --verify --deep --strict --verbose=2 "$APP"

rm -f "$ARCHIVE" "$ARCHIVE.sha256"
ditto -c -k --keepParent "$APP" "$ARCHIVE"
if [[ -n "$NOTARY_PROFILE" ]]; then
  NOTARY_RESULT="$(mktemp)"
  trap 'rm -f "$NOTARY_RESULT"' EXIT
  echo "Submitting the signed app to Apple's notarization service..."
  xcrun notarytool submit "$ARCHIVE" --keychain-profile "$NOTARY_PROFILE" \
    --wait --output-format json > "$NOTARY_RESULT"
  NOTARY_STATUS="$(plutil -extract status raw -o - "$NOTARY_RESULT")"
  if [[ "$NOTARY_STATUS" != Accepted ]]; then
    cat "$NOTARY_RESULT" >&2
    echo "Notarization was not accepted; no release archive is ready." >&2
    exit 1
  fi
  xcrun stapler staple "$APP"
  xcrun stapler validate "$APP"
  rm -f "$ARCHIVE"
  ditto -c -k --keepParent "$APP" "$ARCHIVE"
fi
(
  cd "$ROOT/dist"
  shasum -a 256 "$(basename "$ARCHIVE")" > "$(basename "$ARCHIVE").sha256"
)
echo "Built $APP"
echo "Archive: $ARCHIVE"
