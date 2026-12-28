#!/bin/bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
temp=$(mktemp -d)
lib=$(find "$CARGO_TARGET_DIR/release" -name 'libminisign_verify-*.rlib' -type f)
test -f "$lib"
rustc --edition 2021 "$root/verify-mac-update.rs" --extern "minisign_verify=$lib" -o "$temp/verify"
printf %s "$LIBRAVION_UPDATER_PUBKEY" | /usr/bin/base64 -D > "$temp/public"
base64 -D -i "$1.sig" > "$temp/signature"
"$temp/verify" "$1" "$temp/public" "$temp/signature" "$2"
