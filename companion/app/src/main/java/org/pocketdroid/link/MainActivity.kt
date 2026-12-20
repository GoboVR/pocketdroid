// SPDX-License-Identifier: GPL-3.0-or-later
package org.pocketdroid.link

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Small setup screen: explains the two permissions and starts the Link service. */
class MainActivity : Activity() {
    private lateinit var notificationText: TextView
    private lateinit var usageText: TextView
    private lateinit var serviceText: TextView
    private lateinit var startButton: Button
    private lateinit var stopButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 100)
        }
        setContentView(buildUi())
        startLinkService()
    }

    override fun onResume() {
        super.onResume()
        refreshState()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        refreshState()
    }

    private fun dp(value: Int): Int {
        return TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
    }

    private fun heading(text: String, sizeSp: Float): TextView {
        return TextView(this).apply {
            this.text = text
            setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
            setTypeface(typeface, Typeface.BOLD)
            setPadding(0, dp(4), 0, dp(8))
        }
    }

    private fun body(text: String): TextView {
        return TextView(this).apply {
            this.text = text
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            setPadding(0, dp(2), 0, dp(10))
        }
    }

    private fun button(label: String, onClick: () -> Unit): Button {
        return Button(this).apply {
            text = label
            isAllCaps = false
            setOnClickListener { onClick() }
        }
    }

    private fun buildUi(): View {
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.START
            setPadding(dp(22), dp(22), dp(22), dp(22))
        }
        layout.addView(heading("Pocketdroid Link", 26f))
        layout.addView(
            body(
                "Pocketdroid Link lets the Pocketdroid desktop app read the Android status, " +
                    "active notifications and the foreground app on this Android.\n\n" +
                    "It listens only on a local socket that adb can reach. It has no internet " +
                    "permission, sends no telemetry and stores no notification history.",
            ),
        )

        layout.addView(heading("Permissions", 18f))
        notificationText = body("")
        layout.addView(notificationText)
        layout.addView(
            button("Open notification access") {
                openSettings(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
            },
        )
        usageText = body("")
        layout.addView(usageText)
        layout.addView(
            button("Open usage access") {
                openSettings(Settings.ACTION_USAGE_ACCESS_SETTINGS)
            },
        )
        layout.addView(
            body(
                "Turn on Notification access so Pocketdroid can show notifications. " +
                    "Turn on Usage access so Pocketdroid can see which app is in front.",
            ),
        )

        layout.addView(heading("Link service", 18f))
        serviceText = body("")
        layout.addView(serviceText)
        startButton = button("Start Link") {
            startLinkService()
            scheduleRefresh()
        }
        stopButton = button("Stop Link") {
            stopLinkService()
            scheduleRefresh()
        }
        layout.addView(startButton)
        layout.addView(stopButton)

        val scroll = ScrollView(this)
        scroll.addView(layout)
        return scroll
    }

    private fun startLinkService() {
        try {
            startForegroundService(Intent(this, LinkService::class.java))
        } catch (_: Exception) {
            // The state line shows the service state; no secret is ever shown here.
        }
    }

    private fun stopLinkService() {
        stopService(Intent(this, LinkService::class.java))
    }

    private fun scheduleRefresh() {
        serviceText.postDelayed({ refreshState() }, 350)
    }

    private fun refreshState() {
        if (!::notificationText.isInitialized) return
        val notifications = LinkProtocol.isNotificationAccessEnabled(this)
        val usage = LinkProtocol.hasUsageAccess(this)
        notificationText.text =
            "Notification access: ${if (notifications) "Granted" else "Not granted"}"
        usageText.text = "Usage access: ${if (usage) "Granted" else "Not granted"}"
        val running = LinkService.isRunning()
        serviceText.text = if (running) LinkService.stateText else "Stopped"
        startButton.isEnabled = !running
        stopButton.isEnabled = running
    }

    private fun openSettings(action: String) {
        try {
            startActivity(Intent(action))
        } catch (_: Exception) {
            try {
                startActivity(Intent(Settings.ACTION_SETTINGS))
            } catch (_: Exception) {
            }
        }
    }
}
