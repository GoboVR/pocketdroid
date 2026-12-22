# Pocketdroid Link companion app

Small Android app (GPL-3.0-or-later) for [Pocketdroid](../README.md). It gives the desktop app
status, active notifications and the foreground app through a local socket reached over an adb
forward. See [docs/LINK_PROTOCOL.md](../docs/LINK_PROTOCOL.md) for protocol v1.

## Properties

- Package: `org.pocketdroid.link`, version `1.0.0`, minimum Android 10 (API 29), target API 35.
- No `INTERNET` permission, no telemetry, no stored history and no root.
- Pure Android framework APIs (no AndroidX dependencies).
- `LinkService` runs in the foreground and listens only on the Android local socket
  `pocketdroid_link` (`LocalServerSocket`; no TCP port and no `INTERNET` permission).
- `LinkNotificationListener` reads active notifications only.
- `MainActivity` shows the two permission states and opens the Android settings screens.

## Build

Needs JDK 17, Gradle 8.11.1, Android SDK platform 35 and build-tools 35.0.0:

```
cd companion
ANDROID_HOME=/path/to/Android/Sdk ./gradlew --no-daemon assembleDebug
ANDROID_HOME=/path/to/Android/Sdk ./gradlew --no-daemon assembleRelease
```

The APK is `app/build/outputs/apk/debug/app-debug.apk` (signed with the debug key, ready to
install for testing).

### Release signing

The release build is signed automatically when `keystore.properties` exists in `companion/`.
Keep the keystore and its passwords out of git and make a secure backup: Android refuses updates
signed with a different key. The file has this form (relative `storeFile` is resolved from
`companion/`):

```
storeFile=link-release.jks
storePassword=<password>
keyAlias=pocketdroid-link
keyPassword=<same password>
```

The Pocketdroid release key is stored on jarvis at `~/.config/pocketdroid/link-release.jks`
with its properties in `~/.config/pocketdroid/keystore.properties` (mode 0600). Copy both into
`companion/` for a signed build; `.gitignore` excludes them. Build with
`./gradlew --no-daemon assembleRelease`; the signed APK is
`app/build/outputs/apk/release/app-release.apk`. Verify it with
`apksigner verify --print-certs app/build/outputs/apk/release/app-release.apk`.
Without `keystore.properties`, the release build is unsigned. The current signed build is saved at
`dist/pocketdroid-link-1.0.0-release.apk` (SHA-256 `bba37261…45352`, gitignored). The Linux and Windows
bundle scripts copy it into the app folder as `pocketdroid-link.apk` beside the CLI; `link install` finds
that file automatically.

## Install for a test

The host CLI will install the APK, write the per-instance secret and start the app. With adb by
hand:

```
adb -s <serial> install -r app/build/outputs/apk/debug/app-debug.apk
adb -s <serial> shell mkdir -p /sdcard/Android/data/org.pocketdroid.link/files
adb -s <serial> shell "printf '%s' '<64 lowercase hex secret>' > /sdcard/Android/data/org.pocketdroid.link/files/link_secret"
adb -s <serial> shell chmod 644 /sdcard/Android/data/org.pocketdroid.link/files/link_secret
adb -s <serial> shell am start -n org.pocketdroid.link/.MainActivity
```

Then turn on Notification access and Usage access in the app. Pocketdroid writes the secret
itself; do not share it or put it in logs.
