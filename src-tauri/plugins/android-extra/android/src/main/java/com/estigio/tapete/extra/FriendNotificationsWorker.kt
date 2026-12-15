package com.estigio.tapete.extra

import android.Manifest
import android.app.ActivityManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONArray
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * **Message notifications with the app closed** (Tapete plan, D4b). WorkManager wakes it every
 * ~15 minutes, only with a network; Rust looks at the server without collecting anything (the
 * messages stay there until the app is opened) and says what to notify: "Message from <nickname>",
 * never the text.
 *
 * With the app in the foreground it does nothing: the app already notifies
 * (`friends/notifications.rs`). 🛑 It never writes or moves the identity files: it only reads them
 * (the app does that on startup).
 */
open class FriendNotificationsWorker(context: Context, params: WorkerParameters) :
    Worker(context, params) {

    companion object {
        private const val WORK_NAME = "tapete-friend-checks"

        /** The queued job of 4.2: it carries the earlier class name (`LegacyWorkers.kt`), so it is
         * cancelled and queued again under another name. */
        private const val WORK_NAME_4_2 = "tapete-friend-notifications"
        private const val PREFERENCES = "tapete-friend-notifications"
        private const val DATA_KEY = "data"

        /** Those of 4.1: its queued job is cancelled and its preferences cleared on scheduling. */
        private const val OLD_WORK_NAME = "tapete-avisos-amigos"
        private const val OLD_PREFERENCES = "tapete-avisos-amigos"
        private const val OLD_DATA_KEY = "datos"

        /** The channel of Tauri's notification plugin: the notifications of the open app and
         * these ones share the system settings. */
        private const val CHANNEL = "default"

        /** The Tapete green, for the small icon and the accent of the notification. */
        private const val COLOR = 0xFF2E7D32.toInt()

        /**
         * Shows a friends notification: the `Worker`'s and also the open app's
         * (`friends/notifications.rs` via `friendNotification`), so that both carry the Tapete icon and the
         * full text. One per friend: their next one replaces the previous one.
         */
        fun notifyFriend(context: Context, friend: String, title: String, body: String) {
            val manager = context.getSystemService(NotificationManager::class.java)
            if (manager.getNotificationChannel(CHANNEL) == null) {
                manager.createNotificationChannel(
                    NotificationChannel(CHANNEL, title, NotificationManager.IMPORTANCE_DEFAULT),
                )
            }
            val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
            val onTap = open?.let {
                PendingIntent.getActivity(
                    context,
                    0,
                    it,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
            }
            val notification = NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_tapete_notification)
                .setColor(COLOR)
                .setContentTitle(title)
                .setContentText(body)
                // Expanded (as some skins show it, MIUI among them), the text is still there.
                .setStyle(NotificationCompat.BigTextStyle().bigText(body))
                .setCategory(NotificationCompat.CATEGORY_MESSAGE)
                .setAutoCancel(true)
                .setContentIntent(onTap)
                .build()
            try {
                NotificationManagerCompat.from(context).notify(friend.hashCode(), notification)
            } catch (ex: SecurityException) {
                // No permission to notify.
            }
        }

        /** With the data folder it schedules it (if it already was, it stays as it was); without
         * it, it cancels it. */
        fun schedule(context: Context, dataDir: String?) {
            val workManager = WorkManager.getInstance(context)
            val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
            workManager.cancelUniqueWork(OLD_WORK_NAME)
            workManager.cancelUniqueWork(WORK_NAME_4_2)
            context.getSharedPreferences(OLD_PREFERENCES, Context.MODE_PRIVATE)
                .edit().remove(OLD_DATA_KEY).apply()
            if (dataDir == null) {
                workManager.cancelUniqueWork(WORK_NAME)
                preferences.edit().remove(DATA_KEY).apply()
                return
            }
            preferences.edit().putString(DATA_KEY, dataDir).apply()
            val request = PeriodicWorkRequestBuilder<FriendNotificationsWorker>(15, TimeUnit.MINUTES)
                .setConstraints(
                    Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build(),
                )
                .build()
            workManager.enqueueUniquePeriodicWork(
                WORK_NAME,
                ExistingPeriodicWorkPolicy.KEEP,
                request,
            )
        }
    }

    override fun doWork(): Result {
        if (isInForeground() || !canNotify()) return Result.success()
        // Until the updated app is opened, only what 4.1 saved is there (and its job is the one
        // running).
        val dataDir = saved(PREFERENCES, DATA_KEY) ?: saved(OLD_PREFERENCES, OLD_DATA_KEY)
            ?: return Result.success()
        val key = readKey(File(dataDir)) ?: return Result.success()
        val json = try {
            System.loadLibrary("tapete_lib")
            NativeBridge.checkNotifications(dataDir, key)
        } catch (ex: Throwable) {
            null
        } finally {
            key.fill(0)
        }
        // A failure (no server, no real network): it is tried again on the next round.
        if (json == null) return Result.success()
        try {
            val notices = JSONArray(json)
            for (i in 0 until notices.length()) {
                val n = notices.getJSONObject(i)
                notifyFriend(applicationContext, n.getString("friend"), n.getString("title"), n.getString("body"))
            }
        } catch (ex: Exception) {
            // Broken JSON: nothing to show.
        }
        return Result.success()
    }

    private fun saved(preferences: String, key: String): String? =
        applicationContext.getSharedPreferences(preferences, Context.MODE_PRIVATE)
            .getString(key, null)

    private fun isInForeground(): Boolean {
        val state = ActivityManager.RunningAppProcessInfo()
        ActivityManager.getMyMemoryState(state)
        return state.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

    private fun canNotify(): Boolean {
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(
                applicationContext,
                Manifest.permission.POST_NOTIFICATIONS,
            ) != PackageManager.PERMISSION_GRANTED
        ) {
            return false
        }
        return NotificationManagerCompat.from(applicationContext).areNotificationsEnabled()
    }

    /**
     * The key as the app picks it on startup (`net::identity::load_or_create`): from `identity/`,
     * or from the folder of 4.1 while the app has not moved it yet; the plaintext one (not sealed
     * yet, or after an import that could not seal) and, failing that, the sealed one.
     */
    private fun readKey(data: File): ByteArray? {
        var folder = File(data, "identity")
        var plain = File(folder, "key")
        var sealed = File(folder, "key.sealed")
        if (!plain.isFile && !sealed.isFile) {
            folder = File(data, "identidad")
            plain = File(folder, "clave")
            sealed = File(folder, "clave.sellada")
        }
        if (plain.isFile) {
            val bytes = plain.readBytes()
            if (bytes.size == 32) return bytes
        }
        if (!sealed.isFile) return null
        return try {
            Vault.open(sealed.readBytes()).takeIf { it.size == 32 }
        } catch (ex: Exception) {
            null
        }
    }
}
