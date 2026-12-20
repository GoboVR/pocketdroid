// SPDX-License-Identifier: GPL-3.0-or-later
package org.pocketdroid.link

import android.app.AppOpsManager
import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.ComponentName
import android.content.Context
import android.os.Process
import android.provider.Settings
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import kotlin.math.floor

/** Shared constants, authentication helpers and Android access checks for Link v1. */
object LinkProtocol {
    const val SOCKET_NAME = "pocketdroid_link"
    const val PROTOCOL_VERSION = 1
    const val APP_VERSION = "1.0.0"
    const val SECRET_FILE_NAME = "link_secret"
    const val MAX_LINE_BYTES = 1024 * 1024
    const val MAX_TITLE_CHARS = 500
    const val MAX_TEXT_CHARS = 500
    const val MAX_KEY_CHARS = 300
    const val MAX_PACKAGE_CHARS = 255

    private val HEX64 = Regex("^[0-9a-f]{64}$")
    private val random = SecureRandom()

    fun newNonceHex(): String {
        val bytes = ByteArray(32)
        random.nextBytes(bytes)
        return toHex(bytes)
    }

    fun toHex(bytes: ByteArray): String {
        val out = StringBuilder(bytes.size * 2)
        for (b in bytes) {
            out.append(String.format("%02x", b.toInt() and 0xff))
        }
        return out.toString()
    }

    fun fromHex(text: String): ByteArray? {
        if (text.length % 2 != 0) return null
        val out = ByteArray(text.length / 2)
        for (i in out.indices) {
            val hi = Character.digit(text[i * 2], 16)
            val lo = Character.digit(text[i * 2 + 1], 16)
            if (hi < 0 || lo < 0) return null
            out[i] = ((hi shl 4) or lo).toByte()
        }
        return out
    }

    /** Return the 32 secret bytes, or null when the file text is missing or malformed. */
    fun parseSecret(text: String?): ByteArray? {
        val trimmed = text?.trim() ?: return null
        if (!HEX64.matches(trimmed)) return null
        return fromHex(trimmed)
    }

    fun hmacHex(secret: ByteArray, label: String, nonce: ByteArray): String {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(secret, "HmacSHA256"))
        mac.update(label.toByteArray(Charsets.US_ASCII))
        mac.update(nonce)
        return toHex(mac.doFinal())
    }

    fun constantTimeEquals(a: String, b: String): Boolean {
        return MessageDigest.isEqual(
            a.toByteArray(Charsets.US_ASCII),
            b.toByteArray(Charsets.US_ASCII),
        )
    }

    fun isNotificationAccessEnabled(context: Context): Boolean {
        val enabled = Settings.Secure.getString(
            context.contentResolver,
            "enabled_notification_listeners",
        ) ?: return false
        val expected = ComponentName(context.packageName, LinkNotificationListener::class.java.name)
        return enabled.split(':').any { ComponentName.unflattenFromString(it) == expected }
    }

    fun hasUsageAccess(context: Context): Boolean {
        val appOps = context.getSystemService(Context.APP_OPS_SERVICE) as? AppOpsManager
            ?: return false
        val mode = appOps.unsafeCheckOpNoThrow(
            AppOpsManager.OPSTR_GET_USAGE_STATS,
            Process.myUid(),
            context.packageName,
        )
        return mode == AppOpsManager.MODE_ALLOWED
    }

    /** Last ACTIVITY_RESUMED event in the last 10 minutes, or null when there is none. */
    fun foregroundPackage(context: Context): String? {
        val usage = context.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager
            ?: return null
        val end = System.currentTimeMillis()
        val events = usage.queryEvents(end - 10 * 60 * 1000L, end) ?: return null
        val event = UsageEvents.Event()
        var lastPackage: String? = null
        var lastStamp = Long.MIN_VALUE
        while (events.hasNextEvent()) {
            events.getNextEvent(event)
            if (event.eventType == UsageEvents.Event.ACTIVITY_RESUMED &&
                event.timeStamp >= lastStamp
            ) {
                lastStamp = event.timeStamp
                lastPackage = event.packageName
            }
        }
        return lastPackage
    }

    fun isWholeLimit(value: Any?, min: Int, max: Int): Int? {
        if (value !is Number) return null
        val number = value.toDouble()
        if (!number.isFinite() || number != floor(number)) return null
        if (number < min.toDouble() || number > max.toDouble()) return null
        return number.toInt()
    }
}

class LineTooLongException : IOException("line is longer than the protocol limit")

/** Read one UTF-8 line ending in LF, with a hard byte limit. */
fun readLineBounded(input: InputStream, maxBytes: Int = LinkProtocol.MAX_LINE_BYTES): String? {
    val out = ByteArrayOutputStream()
    while (true) {
        val b = input.read()
        if (b == -1) {
            if (out.size() == 0) return null
            break
        }
        if (b == '\n'.code) break
        out.write(b)
        if (out.size() > maxBytes) throw LineTooLongException()
    }
    var text = out.toString(Charsets.UTF_8.name())
    if (text.endsWith("\r")) text = text.dropLast(1)
    return text
}
