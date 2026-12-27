package dev.clipcraft.clipcraft

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build

/**
 * Tells the system that a film is being made, so that it neither slows down nor ends the app while
 * another one is in front, and shows how far it is.
 */
class ExportNotice : Service() {
    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING
        } else {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
        }
        // Refused when the app is no longer in front; then the export goes on as it can.
        val shown = runCatching { startForeground(ID, note(this), type) }.isSuccess
        begun = true
        if (!shown || !wanted) stopSelf()
        return START_NOT_STICKY
    }

    /** After some hours the system wants it to end. The export itself goes on. */
    override fun onTimeout(startId: Int, type: Int) = stopSelf()

    override fun onDestroy() {
        begun = false
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "export"
        private const val ID = 2

        // Used on the main thread only.
        private var wanted = false
        private var begun = false
        private var title = ""
        private var percent = 0

        /** Shows how far an export is, or with null that there is none any more. */
        fun show(context: Context, title: String, percent: Int?) {
            val service = Intent(context, ExportNotice::class.java)
            if (percent == null) {
                wanted = false
                // Ended before it began, the system would end the app; it then ends itself.
                if (begun) context.stopService(service)
                return
            }
            this.title = title
            this.percent = percent
            val manager = context.getSystemService(NotificationManager::class.java)
            if (wanted) return manager.notify(ID, note(context))
            manager.createNotificationChannel(NotificationChannel(CHANNEL, title, NotificationManager.IMPORTANCE_LOW))
            wanted = runCatching { context.startForegroundService(service) }.isSuccess
        }

        private fun note(context: Context): Notification {
            val open = PendingIntent.getActivity(
                context, 0, Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE,
            )
            return Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_upload)
                .setContentTitle(title)
                .setContentText("$percent%")
                .setProgress(100, percent, false)
                .setContentIntent(open)
                .setOnlyAlertOnce(true)
                .setOngoing(true)
                .build()
        }
    }
}
