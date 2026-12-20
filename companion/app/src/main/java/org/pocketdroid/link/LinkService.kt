// SPDX-License-Identifier: GPL-3.0-or-later
package org.pocketdroid.link

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.os.Build
import android.os.IBinder
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.File
import java.util.concurrent.Executors

/**
 * Foreground service with the local Link socket.
 *
 * The socket only opens after the host writes a valid link_secret file. The secret is never
 * logged or sent on the socket.
 */
class LinkService : Service() {
    companion object {
        @Volatile
        var stateText: String = "Stopped"
            private set
        @Volatile
        private var running = false

        fun isRunning(): Boolean = running

        private const val CHANNEL_ID = "pocketdroid_link"
        private const val NOTIFICATION_ID = 47321
    }

    @Volatile
    private var stopping = false
    private var serverSocket: LocalServerSocket? = null
    private var acceptThread: Thread? = null
    private val clients = Executors.newCachedThreadPool()

    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
        showForegroundNotification()
        running = true
        stopping = false
        stateText = "Starting"
        startAcceptLoop()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return START_STICKY
    }

    override fun onDestroy() {
        stopping = true
        running = false
        try {
            serverSocket?.close()
        } catch (_: Exception) {
        }
        serverSocket = null
        acceptThread?.interrupt()
        clients.shutdownNow()
        stateText = "Stopped"
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun createNotificationChannel() {
        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Pocketdroid Link",
            NotificationManager.IMPORTANCE_LOW,
        )
        channel.description = "Keeps the local Pocketdroid Link connection ready."
        channel.setShowBadge(false)
        manager.createNotificationChannel(channel)
    }

    private fun notification(): Notification {
        val open = Intent(this, MainActivity::class.java)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val pending = PendingIntent.getActivity(this, 0, open, flags)
        return Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_link)
            .setContentTitle("Pocketdroid Link")
            .setContentText("Pocketdroid Link is ready")
            .setContentIntent(pending)
            .setOngoing(true)
            .setCategory(Notification.CATEGORY_SERVICE)
            .build()
    }

    private fun showForegroundNotification() {
        val notification = notification()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun secretFile(): File {
        return File(getExternalFilesDir(null), LinkProtocol.SECRET_FILE_NAME)
    }

    private fun readSecret(): ByteArray? {
        return try {
            val file = secretFile()
            if (!file.isFile) null else LinkProtocol.parseSecret(file.readText())
        } catch (_: Exception) {
            null
        }
    }

    private fun startAcceptLoop() {
        val thread = Thread({
            while (!stopping) {
                if (readSecret() == null) {
                    stateText = "Waiting for Pocketdroid to write the link secret"
                    if (!sleepQuietly(1000)) break
                    continue
                }
                val socket = try {
                    LocalServerSocket(LinkProtocol.SOCKET_NAME)
                } catch (_: Exception) {
                    stateText = "Could not open the local socket"
                    if (!sleepQuietly(1500)) break
                    continue
                }
                serverSocket = socket
                stateText = "Listening on local socket ${LinkProtocol.SOCKET_NAME}"
                try {
                    while (!stopping) {
                        val client = try {
                            socket.accept()
                        } catch (_: Exception) {
                            break
                        }
                        clients.execute { handleClient(client) }
                    }
                } finally {
                    try {
                        socket.close()
                    } catch (_: Exception) {
                    }
                    if (serverSocket === socket) serverSocket = null
                }
            }
        }, "pocketdroid-link-accept")
        thread.isDaemon = true
        acceptThread = thread
        thread.start()
    }

    private fun sleepQuietly(millis: Long): Boolean {
        return try {
            Thread.sleep(millis)
            !stopping
        } catch (_: InterruptedException) {
            false
        }
    }

    private fun handleClient(socket: LocalSocket) {
        try {
            socket.soTimeout = 15_000
            val input = BufferedInputStream(socket.inputStream)
            val output = BufferedOutputStream(socket.outputStream)
            val secret = readSecret() ?: return

            val nonceHex = LinkProtocol.newNonceHex()
            val nonce = LinkProtocol.fromHex(nonceHex) ?: return
            val hello = JSONObject()
                .put("link", LinkProtocol.PROTOCOL_VERSION)
                .put("nonce", nonceHex)
            writeLine(output, hello.toString())

            val authLine = try {
                readLineBounded(input)
            } catch (_: LineTooLongException) {
                return
            } ?: return
            val auth = try {
                JSONObject(authLine)
            } catch (_: Exception) {
                sendAuthError(output)
                return
            }
            val hostMac = if (auth.optString("op") == "auth") auth.optString("mac", "") else ""
            val expectedHost = LinkProtocol.hmacHex(secret, "host:", nonce)
            if (!LinkProtocol.constantTimeEquals(expectedHost, hostMac)) {
                sendAuthError(output)
                return
            }
            val appMac = LinkProtocol.hmacHex(secret, "app:", nonce)
            val confirmed = JSONObject()
                .put("ok", true)
                .put("protocol", LinkProtocol.PROTOCOL_VERSION)
                .put("mac", appMac)
            writeLine(output, confirmed.toString())

            var malformed = 0
            while (!stopping) {
                val line = try {
                    readLineBounded(input)
                } catch (_: LineTooLongException) {
                    return
                } ?: return
                val (response, badRequest) = handleRequest(line)
                if (badRequest) malformed++
                writeLine(output, response.toString())
                if (malformed >= 3) return
            }
        } catch (_: Exception) {
            // Never log request text, the secret or raw connection errors here.
        } finally {
            try {
                socket.close()
            } catch (_: Exception) {
            }
        }
    }

    private fun sendAuthError(output: BufferedOutputStream) {
        val response = JSONObject()
            .put("ok", false)
            .put("error", JSONObject().put("code", "auth"))
        writeLine(output, response.toString())
    }

    private fun writeLine(output: BufferedOutputStream, line: String) {
        output.write(line.toByteArray(Charsets.UTF_8))
        output.write('\n'.code)
        output.flush()
    }

    private fun success(id: Long, result: JSONObject): JSONObject {
        return JSONObject()
            .put("id", id)
            .put("ok", true)
            .put("result", result)
    }

    private fun failure(id: Long?, code: String, message: String): JSONObject {
        return JSONObject()
            .put("id", id ?: JSONObject.NULL)
            .put("ok", false)
            .put("error", JSONObject().put("code", code).put("message", message))
    }

    private fun parseId(value: Any?): Long? {
        if (value !is Number) return null
        val number = value.toDouble()
        if (!number.isFinite() || number != kotlin.math.floor(number)) return null
        if (number < 1.0 || number > Long.MAX_VALUE.toDouble()) return null
        return number.toLong()
    }

    private fun handleRequest(line: String): Pair<JSONObject, Boolean> {
        val request = try {
            JSONObject(line)
        } catch (_: Exception) {
            return failure(null, "bad_request", "The request is not valid JSON.") to true
        }
        val id = parseId(request.opt("id"))
        if (id == null) {
            return failure(null, "bad_request", "The request needs a positive integer id.") to true
        }
        val opValue = request.opt("op")
        if (opValue !is String || opValue.isEmpty()) {
            return failure(id, "bad_request", "The request needs an op name.") to true
        }
        val params: JSONObject
        if (request.has("params") && !request.isNull("params")) {
            val value = request.opt("params")
            if (value !is JSONObject) {
                return failure(id, "bad_request", "params must be an object.") to true
            }
            params = value
        } else {
            params = JSONObject()
        }

        when (opValue) {
            "status" -> {
                val result = JSONObject()
                    .put("protocol", LinkProtocol.PROTOCOL_VERSION)
                    .put("app", LinkProtocol.APP_VERSION)
                    .put("android", Build.VERSION.RELEASE ?: "")
                    .put("sdk", Build.VERSION.SDK_INT)
                    .put("notificationAccess", LinkProtocol.isNotificationAccessEnabled(this))
                    .put("usageAccess", LinkProtocol.hasUsageAccess(this))
                return success(id, result) to false
            }
            "notifications.list" -> {
                val limit = if (params.has("limit")) {
                    val parsed = LinkProtocol.isWholeLimit(params.opt("limit"), 1, 100)
                    if (parsed == null) {
                        return failure(id, "bad_request", "limit must be a whole number from 1 to 100.") to true
                    }
                    parsed
                } else {
                    50
                }
                if (!LinkProtocol.isNotificationAccessEnabled(this)) {
                    return failure(
                        id,
                        "no_permission",
                        "Turn on Notification access for Pocketdroid Link in Android Settings.",
                    ) to false
                }
                val active = LinkNotificationListener.activeSnapshot() ?: emptyList()
                val list = JSONArray()
                for (item in active.take(limit)) list.put(item)
                return success(id, JSONObject().put("notifications", list)) to false
            }
            "apps.foreground" -> {
                if (!LinkProtocol.hasUsageAccess(this)) {
                    return failure(
                        id,
                        "no_permission",
                        "Turn on Usage access for Pocketdroid Link in Android Settings.",
                    ) to false
                }
                val packageName = LinkProtocol.foregroundPackage(this)
                return success(
                    id,
                    JSONObject().put("package", packageName ?: JSONObject.NULL),
                ) to false
            }
            else -> return failure(id, "unsupported", "This operation is not supported.") to false
        }
    }
}
