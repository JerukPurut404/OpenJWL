#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
tools=$root/target/android-tools
out=$root/target/android-build
mkdir -p "$out"
export PATH="${ANDROID_NDK_HOME:-$tools/android-ndk-r27d}/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
export CC_aarch64_linux_android=aarch64-linux-android26-clang AR_aarch64_linux_android=llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$CC_aarch64_linux_android
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
# Keep the Android-specific Iced event loop adapter isolated from desktop builds.
python3 app/android/prepare.py
cargo build -j 4 --manifest-path "$out/Cargo.toml" --target aarch64-linux-android --release
bash app/android/package.sh
