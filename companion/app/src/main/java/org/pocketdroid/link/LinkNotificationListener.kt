// SPDX-License-Identifier: GPL-3.0-or-later
package org.pocketdroid.link

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONObject

/** Reads active notifications only. No history is stored. */
class LinkNotificationListener : NotificationListenerService() {
    companion object {
        @Volatile
        private var instance: LinkNotificationListener? = null

        /**
         * Return active notifications newest first, or null while the listener is not connected.
         * Each item already has the protocol field limits applied.
         */
        fun activeSnapshot(): List<JSONObject>? {
            val service = instance ?: return null
            val active: Array<StatusBarNotification> = try {
                service.activeNotifications
            } catch (_: Exception) {
                return null
            }
            val items = ArrayList<Pair<Long, JSONObject>>(active.size)
            for (sbn in active) {
                val extras = sbn.notification.extras
                val title = (extras.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: "")
                    .take(LinkProtocol.MAX_TITLE_CHARS)
                var text = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()
                if (text.isNullOrEmpty()) {
                    text = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()
                }
                if (text.isNullOrEmpty()) text = ""
                text = text.take(LinkProtocol.MAX_TEXT_CHARS)
                val item = JSONObject()
                    .put("key", sbn.key.orEmpty().take(LinkProtocol.MAX_KEY_CHARS))
                    .put("package", sbn.packageName.orEmpty().take(LinkProtocol.MAX_PACKAGE_CHARS))
                    .put("title", title)
                    .put("text", text)
                    .put("postedAt", sbn.postTime)
                items.add(sbn.postTime to item)
            }
            items.sortByDescending { it.first }
            return items.map { it.second }
        }
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        instance = this
    }

    override fun onListenerDisconnected() {
        if (instance === this) instance = null
        super.onListenerDisconnected()
    }

    override fun onDestroy() {
        if (instance === this) instance = null
        super.onDestroy()
    }
}
