#!/bin/sh
# Builds the window planner as an Android APK into target/android/: the
# library for arm64 by cargo-ndk, packaged and signed by the SDK's
# build-tools alone. Signs with the keystore at $ANDROID_KEYSTORE_FILE,
# its password in $ANDROID_KEYSTORE_PASSWORD and its key $ANDROID_KEY_ALIAS,
# or, without one, with a throwaway key that no release may carry.
set -eu
cd "$(dirname "$0")"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
# The newest build-tools and platform installed, unless named.
newest() { ls "$ANDROID_HOME/$1" | sort -V | tail -n 1; }
tools="$ANDROID_HOME/build-tools/${BUILD_TOOLS:-$(newest build-tools)}"
platform="$ANDROID_HOME/platforms/${PLATFORM:-$(newest platforms)}/android.jar"
out=../target/android
abi=arm64-v8a

version=$(cargo metadata --format-version 1 --no-deps |
    jq -er '.packages[] | select(.name == "scotfree") | .version')
IFS=. read -r major minor patch <<EOF
$version
EOF
code=$((major * 1000000 + minor * 1000 + ${patch%%-*}))

(cd .. && cargo ndk -t "$abi" rustc --lib --crate-type cdylib --profile dist)

rm -rf "$out"
mkdir -p "$out/res/drawable-nodpi" "$out/lib/$abi"
cp -R res/. "$out/res/"
cp ../web/public/icon-maskable-512.png "$out/res/drawable-nodpi/icon_foreground.png"
cp "../target/aarch64-linux-android/dist/libscotfree.so" "$out/lib/$abi/"

"$tools/aapt2" compile --dir "$out/res" -o "$out/res.zip"
"$tools/aapt2" link -I "$platform" --manifest AndroidManifest.xml \
    --min-sdk-version 29 --target-sdk-version 34 \
    --version-code "$code" --version-name "$version" \
    -o "$out/unaligned.apk" "$out/res.zip"
# Stored, not deflated, so Android maps the library straight from the APK.
(cd "$out" && zip -q -0 -r unaligned.apk "lib")
"$tools/zipalign" -P 16 -f 4 "$out/unaligned.apk" "$out/aligned.apk"

if [ -z "${ANDROID_KEYSTORE_FILE:-}" ]; then
    ANDROID_KEYSTORE_FILE="$out/throwaway.p12"
    ANDROID_KEYSTORE_PASSWORD=throwaway
    ANDROID_KEY_ALIAS=throwaway
    keytool -genkeypair -storetype PKCS12 -keystore "$ANDROID_KEYSTORE_FILE" \
        -alias "$ANDROID_KEY_ALIAS" -keyalg RSA -keysize 2048 -validity 1 \
        -dname "CN=throwaway" -storepass "$ANDROID_KEYSTORE_PASSWORD" 2>/dev/null
fi
export ANDROID_KEYSTORE_PASSWORD
"$tools/apksigner" sign --ks "$ANDROID_KEYSTORE_FILE" \
    --ks-pass env:ANDROID_KEYSTORE_PASSWORD --ks-key-alias "$ANDROID_KEY_ALIAS" \
    --out "$out/scotfree.apk" "$out/aligned.apk"
echo "$(cd "$out" && pwd)/scotfree.apk"
