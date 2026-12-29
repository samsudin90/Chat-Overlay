#!/bin/sh
set -eu
# Build on APFS to avoid AppleDouble sidecars in the app's code signature.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/id.lalatgaming.chat/target}"
npm run tauri -- build --bundles app
app="$CARGO_TARGET_DIR/release/bundle/macos/Lalat Chat.app"
codesign --force --sign - "$app"
codesign --verify "$app"
mkdir -p release
COPYFILE_DISABLE=1 cp -R "$app" release/
codesign --verify "release/Lalat Chat.app"
ditto -c -k --norsrc --keepParent "$app" release/Lalat-Chat-arm64.zip
