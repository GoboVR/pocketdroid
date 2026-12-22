# Pocketdroid Link protocol (small v1)

Pocketdroid Link is the Android companion app (D-040). This is version 1. It covers only data
that adb cannot read well: status, active notifications and the foreground app. It uses no root,
no internet permission and no external network listener. It is not in the public `v0.1.0` release yet.

## App and transport

- Android package: `org.pocketdroid.link`. Version name: `1.0.0`. Minimum Android: 10 (API 29).
- Components: `org.pocketdroid.link.MainActivity`, `org.pocketdroid.link.LinkService` (foreground
  service) and `org.pocketdroid.link.LinkNotificationListener`.
- The service listens only on the Android local (abstract) socket `pocketdroid_link`
  (`LocalServerSocket`), not on a TCP port. Android needs the `INTERNET` permission to open a TCP
  socket, even on loopback; a local socket needs no permission and opens no network listener.
- The host runs `adb -s <serial> forward tcp:0 localabstract:pocketdroid_link`, reads the host port
  from adb's output, connects to `127.0.0.1:<port>`, and runs `adb -s <serial> forward --remove
  tcp:<port>` when it is done. It never connects to a non-loopback address.

## Secret and authentication

- Every instance has a 32-byte secret (`link_secret` in `instance.toml`, 64 lowercase hex characters).
  The host also writes the same 64 hex characters (no spaces; one trailing newline is allowed) to
  `/sdcard/Android/data/org.pocketdroid.link/files/link_secret`, owned by the app's scoped external
  files folder. The host first runs `adb shell mkdir -p` for that folder, pushes the file from a host
  temporary file with mode `0600` to `link_secret.new`, runs `adb shell chmod 644` on it, then renames it
  to `link_secret` with `adb shell mv`, so the app never reads a partial file. If one of these steps
  fails, the host stops with a plain error. Mode `0600` blocked the app in the live test because shared
  storage shows the file as owned by `shell`; `0644` lets the app read it, and Android keeps the
  `Android/data/<package>` folder private to the app. The app reads and trims the file on each new
  connection and closes an idle connection after 15 seconds. If the file is missing or is not 64 lowercase hex
  characters, the app closes the connection (and does not open the listener at service start). The
  secret is never sent on the socket and is never written to logs or diagnostics.
- The connection is authenticated in both directions. HMAC is HMAC-SHA256 with the raw 32 secret
  bytes as the key and lowercase hex output.
  1. The app sends one line: `{"link":1,"nonce":"<64 lowercase hex>"}`. The nonce is 32 random
     bytes from a cryptographic random source, hex-encoded.
  2. The host decodes the secret and nonce. It sends
     `{"op":"auth","mac":"<HMAC(secret, "host:" || nonce_bytes)>"}` (`"host:"` is 5 ASCII bytes
     followed by the 32 nonce bytes).
  3. The app verifies the host MAC in constant time. On failure it sends
     `{"ok":false,"error":{"code":"auth"}}` and closes. On success it sends
     `{"ok":true,"protocol":1,"mac":"<HMAC(secret, "app:" || nonce_bytes)>"}`.
  4. The host verifies the app MAC in constant time. On failure it closes the connection.
- A failed app MAC means the host probably reached another process on the local socket. The host then
  writes a fresh secret and restarts the Link app, and retries the request once.

## Messages

- One JSON object per line, UTF-8, maximum 1 MiB. Lines end with `\n`.
- After authentication the host sends one request at a time:
  `{"id":<positive integer>,"op":"<name>","params":{...}}`. `params` may be omitted when the
  operation has no parameters. The host increments `id` for each request on a connection.
- The app answers `{"id":<same id>,"ok":true,"result":{...}}` or
  `{"id":<same id>,"ok":false,"error":{"code":"<code>","message":"<plain text>"}}`.
- The host waits 5 seconds for a response. On timeout it closes the connection and reconnects on
  the next request; late responses are ignored. If the local socket is not ready yet right after the
  app starts, the host retries the connection for up to 2.5 seconds before it reports an error.
- Error codes: `bad_request` (malformed request or invalid params), `unsupported` (unknown op),
  `no_permission` (Android permission or access not granted) and `auth` (handshake failure).
  `no_permission` does not close the connection. A malformed JSON line or request returns
  `bad_request`; when no valid request `id` is available, the response `id` is `null`. Three
  malformed lines close the connection.

## Operations

| `op` | Request `params` | Result |
| --- | --- | --- |
| `status` | none | `{"protocol":1,"app":"1.0.0","android":"<release>","sdk":<int>,"notificationAccess":<bool>,"usageAccess":<bool>}` |
| `notifications.list` | `{"limit":<int 1..100>}` (optional, default 50) | `{"notifications":[{"key":"...","package":"...","title":"...","text":"...","postedAt":<ms>}]}` newest first |
| `apps.foreground` | none | `{"package":"..."}` or `{"package":null}` |

- `status`: `notificationAccess` is true when the enabled notification listener includes
  `org.pocketdroid.link`. `usageAccess` is true when the app is allowed to read usage stats.
- `notifications.list`: an invalid `limit` returns `bad_request`. Missing notification access
  returns `no_permission`. `key` is the StatusBarNotification key (cut to 300 characters), `package`
  is at most 255 characters, `title` and `text` are cut to 500 characters each (empty string when
  missing), and `postedAt` is milliseconds since the Unix epoch. The app returns active
  notifications only; it stores no history.
- `apps.foreground`: the last `ACTIVITY_RESUMED` usage event in the last 10 minutes, or
  `{"package":null}` when there is none. Missing usage access returns `no_permission`.

## App behavior

- `MainActivity` explains both permissions in plain words and shows their state. It has buttons that
  open Android's Notification access screen and Usage access screen. It starts `LinkService` in the
  foreground with a low-priority ongoing notification (`Pocketdroid Link is ready`).
- The app has no `INTERNET` permission, no telemetry, no stored history and makes no external
  requests. It never asks for root.
- The host installs the APK, writes the secret, and starts the app. If the local socket does not
  answer, the host shows a plain message and a Start Link action. Failed authentication makes the host
  write a new secret, restart the app, and retry the request once.

## Not in v1

- Clipboard get/set: Android 10+ limits clipboard access to the focused app or default keyboard,
  so a background service cannot read it reliably. A later version needs a visible foreground flow.
- Notification dismiss, app launch, file transfer, streaming events (the host polls
  `notifications.list`), virtual displays and per-app windows (scrcpy). Per-app windows run on the
  host through scrcpy and do not use Link.
