#!/bin/sh
# Run by Xcode (Runner target, last build step): builds the Rust library and
# puts it into the app.
set -e
# Xcode's settings are for the app, not for cargo's build scripts. Without them
# cargo builds as in a terminal, and reuses what it built there.
clean() { env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" "$@"; }

cd "$PROJECT_DIR/../rust"
if [ "$CONFIGURATION" = Debug ]; then
  clean cargo build --locked
  built=target/debug
else
  clean cargo build --locked --release
  built=target/release
fi
frameworks="$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH"
mkdir -p "$frameworks"
cp "$built/liblv_bridge.dylib" "$frameworks/"
codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" "$frameworks/liblv_bridge.dylib"
