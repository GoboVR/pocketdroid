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
install for testing). The release build is unsigned; sign it before distribution.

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
