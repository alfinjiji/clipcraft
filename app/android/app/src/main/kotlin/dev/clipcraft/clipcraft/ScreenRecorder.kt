package dev.clipcraft.clipcraft

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaRecorder
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.Display
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlin.math.max
import kotlin.math.min

/**
 * Records the phone's screen into a video of the app while its notification shows. Android asks the
 * person each time, tells them while it runs, and lets them end it from anywhere.
 */
class ScreenRecorder : Service() {
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var recorder: MediaRecorder? = null

    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null || intent.action == STOP || projection != null) {
            stopSelf()
            return START_NOT_STICKY
        }
        val error = try {
            begin(intent)
            null
        } catch (e: Exception) {
            release()
            "The screen could not be recorded"
        }
        running = error == null
        started?.invoke(error)
        started = null
        if (error != null) stopSelf()
        return START_NOT_STICKY
    }

    private fun begin(intent: Intent) {
        val sound = intent.getBooleanExtra(SOUND, false)
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Screen recording", NotificationManager.IMPORTANCE_LOW))
        val stop = PendingIntent.getService(
            this, 0, Intent(this, ScreenRecorder::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE,
        )
        val note = Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.presence_video_online)
            .setContentTitle("ClipCraft records the screen")
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, "Stop", stop).build())
            .setOngoing(true)
            .build()
        var type = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
        if (sound && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
        startForeground(1, note, type)

        @Suppress("DEPRECATION")
        val allowed: Intent = intent.getParcelableExtra(ALLOWED) ?: throw IOException("not allowed")
        val screen = getSystemService(MediaProjectionManager::class.java).getMediaProjection(RESULT_OK, allowed)
            ?: throw IOException("not allowed")
        projection = screen
        screen.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() = stopSelf()
        }, Handler(Looper.getMainLooper()))

        val size = android.graphics.Point()
        @Suppress("DEPRECATION")
        getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY).getRealSize(size)
        // What every phone's encoder takes: at most 1080p, and sides that divide by 16.
        val k = min(1.0, min(1920.0 / max(size.x, size.y), 1088.0 / min(size.x, size.y)))
        val (w, h) = listOf(size.x, size.y).map { max(((it * k).toInt() / 16) * 16, 176) }
        val to = file ?: throw IOException("no file")
        @Suppress("DEPRECATION")
        val r = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(this) else MediaRecorder()
        recorder = r
        if (sound) r.setAudioSource(MediaRecorder.AudioSource.MIC)
        r.setVideoSource(MediaRecorder.VideoSource.SURFACE)
        r.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
        r.setVideoEncoder(MediaRecorder.VideoEncoder.H264)
        if (sound) {
            r.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            r.setAudioEncodingBitRate(160_000)
            r.setAudioSamplingRate(48_000)
        }
        r.setVideoSize(w, h)
        r.setVideoFrameRate(30)
        r.setVideoEncodingBitRate(max(4_000_000, w * h * 5))
        r.setOutputFile(to.path)
        r.setOnErrorListener { _, _, _ -> stopSelf() }
        r.prepare()
        display = screen.createVirtualDisplay(
            "ClipCraft", w, h, resources.displayMetrics.densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.surface, null, null,
        )
        r.start()
    }

    private fun release() {
        // Fails when nothing was recorded; then the file is of no use.
        val whole = runCatching { recorder?.stop() ?: throw IllegalStateException() }.isSuccess
        runCatching { recorder?.release() }
        runCatching { display?.release() }
        runCatching { projection?.stop() }
        recorder = null
        display = null
        projection = null
        if (!whole) forget()
    }

    override fun onDestroy() {
        if (recorder != null) release()
        running = false
        ended?.invoke()
        ended = null
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "screen"
        private const val STOP = "dev.clipcraft.STOP_SCREEN"
        private const val ALLOWED = "allowed"
        private const val SOUND = "sound"
        private const val RESULT_OK = -1

        // The activity and this service live in one process and use these on its main thread.
        var running = false
            private set
        private var file: File? = null
        private var started: ((String?) -> Unit)? = null
        private var ended: (() -> Unit)? = null

        fun start(context: Context, allowed: Intent, sound: Boolean, then: (String?) -> Unit) {
            val folder = File(context.filesDir, "media/${UUID.randomUUID().toString().replace("-", "")}")
            if (!folder.mkdirs()) return then("There is not enough free space")
            forget()
            file = File(folder, "Screen.mp4")
            started = then
            context.startForegroundService(
                Intent(context, ScreenRecorder::class.java).putExtra(ALLOWED, allowed).putExtra(SOUND, sound),
            )
        }

        /** Ends the recording and answers with the video, or null if there is none. */
        fun finish(context: Context, keep: Boolean, then: (String?) -> Unit) {
            val last = {
                if (!keep) forget()
                then(file?.path)
                file = null
            }
            if (!running) return last()
            ended = last
            context.stopService(Intent(context, ScreenRecorder::class.java))
        }

        private fun forget() {
            file?.parentFile?.deleteRecursively()
            file = null
        }
    }
}
