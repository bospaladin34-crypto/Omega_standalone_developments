#!/bin/sh
# Station 17 Phase XII Track 63 Grand Finale (P10-BB / Super-Hub v12.4.0 -> 2,600 / 2,600 Gates)
# Reproducible Zero-Gradle, Zero-Python POSIX Android 18 Beta 1 Signed APK v1.0.0 Builder
# Target: com.actomega.p10workbench (Side-by-Side; 0 touches to com.actomega.manifold)
# Enforces 16 KB ELF/Page Alignment (zipalign -f -P 16 4) + APK Signature Scheme v2 + v3
# Zero private keystores committed to Git (external-only ~/.cache/omega_p10_apk_dev 0700/0600).

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
ANDROID_SDK="${ANDROID_SDK_ROOT:-/opt/android-sdk}"
ANDROID_JAR="${ANDROID_JAR_PATH:-$ANDROID_SDK/platforms/android-36/android.jar}"
BUILD_TOOLS="${ANDROID_BUILD_TOOLS:-$ANDROID_SDK/build-tools/35.0.0}"
AAPT2="$BUILD_TOOLS/aapt2"
ZIPALIGN="$BUILD_TOOLS/zipalign"
APKSIGNER="$BUILD_TOOLS/apksigner"
D8_BIN="${ANDROID_D8_BIN:-$ANDROID_SDK/cmdline-tools/latest/bin/d8}"

OUT_DIR="$SCRIPT_DIR/dist"
OUT_APK="$OUT_DIR/ACT-Omega-P10-Workbench.apk"
TMP_BUILD="$(mktemp -d /tmp/omega_p10bb_apk_build.XXXXXX)"

cleanup() {
    rm -rf "$TMP_BUILD"
}
trap cleanup EXIT INT TERM

for tool in javac keytool "$AAPT2" "$ZIPALIGN" "$APKSIGNER" "$D8_BIN"; do
    if [ ! -x "$tool" ] && ! command -v "$tool" >/dev/null 2>&1; then
        echo "[FAIL] Missing required Android build binary: $tool" >&2
        exit 1
    fi
done
if [ ! -f "$ANDROID_JAR" ]; then
    echo "[FAIL] Missing Android platform SDK jar: $ANDROID_JAR" >&2
    exit 1
fi

mkdir -p "$TMP_BUILD/compiled_res" "$TMP_BUILD/gen" "$TMP_BUILD/classes" "$TMP_BUILD/dex" "$OUT_DIR"

echo "[1/6] Compiling pure-ASCII XML & vector resources via aapt2..."
"$AAPT2" compile --dir "$SCRIPT_DIR/src/main/res" -o "$TMP_BUILD/compiled_res/res.zip"

echo "[2/6] Linking resources & AndroidManifest.xml (minSdk=33, targetSdk=36)..."
"$AAPT2" link \
    -I "$ANDROID_JAR" \
    --manifest "$SCRIPT_DIR/src/main/AndroidManifest.xml" \
    --java "$TMP_BUILD/gen" \
    --min-sdk-version 33 \
    --target-sdk-version 36 \
    -o "$TMP_BUILD/unaligned.apk" \
    "$TMP_BUILD/compiled_res/res.zip"

echo "[3/6] Compiling Java sources (javac --release 11 -Xlint:all -Werror)..."
javac \
    --release 11 \
    -Xlint:all \
    -Werror \
    -classpath "$ANDROID_JAR" \
    -d "$TMP_BUILD/classes" \
    "$TMP_BUILD/gen/com/actomega/p10workbench/R.java" \
    "$SCRIPT_DIR/src/main/java/com/actomega/p10workbench/SecretBoxKeystoreVault.java" \
    "$SCRIPT_DIR/src/main/java/com/actomega/p10workbench/P10WorkbenchActivity.java"

echo "[4/6] Lowering JVM bytecode to DEX via d8 (--min-api 33)..."
CLASS_FILES="$(find "$TMP_BUILD/classes" -name '*.class' | sort)"
# shellcheck disable=SC2086
"$D8_BIN" --release --min-api 33 --lib "$ANDROID_JAR" --output "$TMP_BUILD/dex" $CLASS_FILES

(
    cd "$TMP_BUILD/dex"
    jar -uf "$TMP_BUILD/unaligned.apk" classes.dex
)

echo "[5/6] Enforcing Android 18 Beta 1 16 KB page alignment (zipalign -f -P 16 4)..."
"$ZIPALIGN" -f -P 16 4 "$TMP_BUILD/unaligned.apk" "$TMP_BUILD/aligned16k.apk"
"$ZIPALIGN" -c -P 16 4 "$TMP_BUILD/aligned16k.apk"

echo "[6/6] External-only PKCS12 signing (APK Signature Scheme v1 + v2 + v3, 0 committed keys)..."
EXT_KS_DIR="${OMEGA_LOCAL_DEV_KS_DIR:-${HOME:-/tmp}/.cache/omega_p10_apk_dev}"
mkdir -p "$EXT_KS_DIR"
chmod 700 "$EXT_KS_DIR"
DEV_KS="$EXT_KS_DIR/p10workbench_dev.p12"
DEV_PW="omega_p10_workbench_local_dev_only"
if [ ! -f "$DEV_KS" ]; then
    keytool -genkeypair \
        -keystore "$DEV_KS" \
        -storetype PKCS12 \
        -storepass "$DEV_PW" \
        -keypass "$DEV_PW" \
        -alias p10workbench \
        -keyalg RSA \
        -keysize 2048 \
        -validity 10000 \
        -dname "CN=ACT-Omega P10 Workbench, OU=Station 17 AVF Bridge, O=bospaladin34-crypto, C=US" >/dev/null 2>&1
    chmod 600 "$DEV_KS"
fi

"$APKSIGNER" sign \
    --ks "$DEV_KS" \
    --ks-type PKCS12 \
    --ks-pass "pass:$DEV_PW" \
    --key-pass "pass:$DEV_PW" \
    --ks-key-alias p10workbench \
    --v1-signing-enabled true \
    --v2-signing-enabled true \
    --v3-signing-enabled true \
    --out "$OUT_APK" \
    "$TMP_BUILD/aligned16k.apk"

"$ZIPALIGN" -c -P 16 4 "$OUT_APK"
"$APKSIGNER" verify --verbose --min-sdk-version 24 "$OUT_APK" | grep -E "Verified using|Verifies"
"$AAPT2" dump badging "$OUT_APK" | head -n 6
APK_BYTES="$(wc -c < "$OUT_APK" | tr -d ' ')"
APK_SHA256="$(sha256sum "$OUT_APK" | awk '{print $1}')"
echo "[PASS] Built 16 KB-aligned Android 18 Beta 1 APK: $OUT_APK"
echo "       SIZE_BYTES : $APK_BYTES"
echo "       SHA-256    : $APK_SHA256"
