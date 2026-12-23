#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
tools=$PWD/target/android-tools
out=$PWD/target/android-build
platform=${ANDROID_JAR:-$tools/android-35/android.jar}
bt=${ANDROID_BUILD_TOOLS:-$tools/android-15}
dest=$PWD/OpenJWL-native/OpenJWL-arm64.apk
mkdir -p "$out/classes" "$out/dex" OpenJWL-native
java -jar "$tools/ecj.jar" -1.8 -classpath "$platform" -d "$out/classes" app/android/ReaderActivity.java
java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --min-api 26 --lib "$platform" --output "$out/dex" "$out/classes/org/openjwl/reader/ReaderActivity.class"
"$bt/aapt2" compile --dir app/android/res -o "$out/resources.flata"
"$bt/aapt2" link -I "$platform" --manifest app/android/AndroidManifest.xml -o "$out/base.apk" "$out/resources.flata"
cd "$out"
python3 - <<'PY'
from zipfile import ZipFile, ZIP_DEFLATED
with ZipFile('base.apk','a') as apk:
    apk.write('dex/classes.dex','classes.dex',ZIP_DEFLATED)
    apk.write('target/aarch64-linux-android/release/libopenjwl.so','lib/arm64-v8a/libopenjwl.so',ZIP_DEFLATED)
PY
"$bt/zipalign" -f 4 base.apk aligned.apk
if [[ ! -f test.keystore ]]; then
    (umask 077; keytool -genkeypair -keystore test.keystore -alias openjwl -storepass android -keypass android -keyalg RSA -keysize 3072 -validity 10000 -dname 'CN=OpenJWL Local Test')
fi
apksigner sign --ks test.keystore --ks-pass pass:android --out signed.apk aligned.apk
apksigner verify --verbose signed.apk
"$bt/zipalign" -c 4 signed.apk
"$bt/aapt2" dump badging signed.apk | grep -E '^(package|launchable-activity|native-code|minSdkVersion|targetSdkVersion)'
install -m644 signed.apk "$dest"
