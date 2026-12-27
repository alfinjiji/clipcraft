package dev.clipcraft.clipcraft

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What went wrong lately, for a report that only the person can pass on. */
object Problems {
    private const val MOST = 200_000L

    /** The file the interface and the engine write into, too. */
    private fun notes(context: Context) = File(context.filesDir, "problems.txt")

    /** Notes what ends the app, then lets it end. */
    fun watch(context: Context) {
        val notes = notes(context)
        val before = Thread.getDefaultUncaughtExceptionHandler()
        if (before is Watcher) return
        Thread.setDefaultUncaughtExceptionHandler(Watcher(notes, before))
    }

    private class Watcher(val notes: File, val before: Thread.UncaughtExceptionHandler?) : Thread.UncaughtExceptionHandler {
        override fun uncaughtException(t: Thread, e: Throwable) {
            runCatching {
                if (notes.length() < MOST) notes.appendText("${time(System.currentTimeMillis())} app: ${e.stackTraceToString().take(8_000)}\n")
            }
            before?.uncaughtException(t, e)
        }
    }

    private fun time(at: Long) = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(Date(at))

    /** The phone, and how the app ended the last times, which Android 11 and newer remember. */
    fun report(context: Context): String = buildString {
        val memory = ActivityManager.MemoryInfo()
        val manager = context.getSystemService(ActivityManager::class.java)
        manager.getMemoryInfo(memory)
        appendLine("${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}, ${Build.SUPPORTED_ABIS.firstOrNull()}, ${memory.totalMem shr 20} MB")
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return@buildString
        for (x in manager.getHistoricalProcessExitReasons(null, 0, 16)) {
            val why = when (x.reason) {
                ApplicationExitInfo.REASON_ANR -> "did not answer"
                ApplicationExitInfo.REASON_CRASH -> "app error"
                ApplicationExitInfo.REASON_CRASH_NATIVE -> "engine error"
                ApplicationExitInfo.REASON_LOW_MEMORY -> "memory was needed"
                ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE -> "used too much"
                ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "could not start"
                ApplicationExitInfo.REASON_SIGNALED -> "signal ${x.status}"
                else -> continue // Closed by the person or the system in good order.
            }
            appendLine("${time(x.timestamp)} ${x.processName.substringAfter(':', "app")} ended: $why, ${x.pss shr 10} MB, ${x.description.orEmpty().take(300)}")
            if (x.reason == ApplicationExitInfo.REASON_ANR) {
                runCatching { x.traceInputStream?.use { it.bufferedReader().readText(6_000) } }.getOrNull()?.let(::appendLine)
            }
        }
    }

    private fun java.io.Reader.readText(most: Int): String {
        val part = CharArray(most)
        var n = 0
        while (n < most) {
            val got = read(part, n, most - n)
            if (got < 0) break
            n += got
        }
        return String(part, 0, n)
    }
}
