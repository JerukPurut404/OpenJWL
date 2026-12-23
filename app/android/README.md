# OpenJWL Android preview

Run `bash app/android/build.sh` from the project root on Linux x86-64.
The result is `OpenJWL-native/OpenJWL-arm64.apk` for ARM64 phones and tablets
running Android 8.0 or later. Package ID `org.openjwl.reader` keeps this
installation separate from JW Library.

This build uses the Rust desktop sources and Iced's software renderer.
The build script generates an isolated manifest and adapts a cached copy of
iced_winit 0.13.0 under target/android-build. It leaves the desktop dependency
tree and the Cargo registry intact.

## Build tools

- Install the Rust target with `rustup target add aarch64-linux-android`.
  Run `cargo fetch --locked` from this workspace to cache the Iced sources.
- Provide Python 3, Java 11, keytool and apksigner on PATH.
- Use Android NDK r27d, Android SDK Platform 35 and Build Tools 35.0.0.
  Set ANDROID_NDK_HOME, ANDROID_JAR (full path to android.jar), and
  ANDROID_BUILD_TOOLS or use the local paths in build.sh and package.sh.
- The Java compiler is Eclipse ECJ 3.32.0 in target/android-tools/ecj.jar.

The APK uses a **local test signing key** in target/android-build/test.keystore.
Keep that file private and retain it across builds to install updates over
this preview. Cleaning target removes it. Use a separate protected release
signing process for distribution.

## Device checks

Open the app and check text rendering, navigation, rotation and return from
the system file picker. Import a JWPUB, tap a citation, and scroll through
the reader. Test your keyboard with search and notes. Media opens in an
Android video dialog or an external link handler. Desktop mpv controls and
mini playback are unavailable. File imports are copied into private storage.
Backup exports go to the app-specific external files directory under Backups.
Copy important exports off the device before uninstalling.
