package dev.clipcraft.clipcraft

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.provider.Settings
import java.io.File
import java.io.IOException

/** Hands a downloaded version, whose bytes were checked, to the system, which asks the person before it installs it. */
object Updates {
    const val STARTED = "started"
    const val OTHER_KEY = "other_key"

    private var told: ((String?) -> Unit)? = null

    /** [then] hears later that it was not installed, and why if the system says. */
    fun install(context: Context, file: File, then: (String?) -> Unit): String {
        val from = context.packageManager
        @Suppress("DEPRECATION")
        val both = PackageManager.GET_SIGNING_CERTIFICATES or PackageManager.GET_SIGNATURES
        val new = from.getPackageArchiveInfo(file.path, both)
        if (new == null || new.packageName != context.packageName) throw IOException("That is not a version of ClipCraft")
        val mine = from.getPackageInfo(context.packageName, both)
        // Android replaces an app only with one of the same signer.
        if (signers(new).isNotEmpty() && signers(new) != signers(mine)) {
            keep(context, file)
            return OTHER_KEY
        }
        val installer = from.packageInstaller
        // What an earlier attempt left.
        installer.mySessions.forEach { runCatching { installer.abandonSession(it.sessionId) } }
        val wish = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        wish.setAppPackageName(context.packageName)
        wish.setSize(file.length())
        val id = installer.createSession(wish)
        try {
            installer.openSession(id).use { s ->
                s.openWrite("app", 0, file.length()).use { out ->
                    file.inputStream().use { it.copyTo(out, 1 shl 20) }
                    s.fsync(out)
                }
                // The system fills in what became of it.
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
                val answer = PendingIntent.getBroadcast(context, id, Intent(context, Answer::class.java), flags)
                told = then
                s.commit(answer.intentSender)
            }
        } catch (e: Exception) {
            runCatching { installer.abandonSession(id) }
            throw IOException("The new version could not be handed to the system", e)
        }
        return STARTED
    }

    /** Android 10 leaves out `signingInfo` for a file. Empty if it says nothing at all; it then checks by itself. */
    private fun signers(p: PackageInfo): Set<String> {
        @Suppress("DEPRECATION")
        val all = p.signingInfo?.apkContentsSigners?.takeIf { it.isNotEmpty() } ?: p.signatures
        return all.orEmpty().filterNotNull().map { it.toCharsString() }.toSet()
    }

    /** Puts the file where it can be opened once this app is gone. */
    private fun keep(context: Context, file: File) {
        val into = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val to = context.contentResolver
        // Only this app's own earlier copy of the same version.
        runCatching { to.delete(into, "${MediaStore.MediaColumns.DISPLAY_NAME} = ?", arrayOf(file.name)) }
        val item = to.insert(into, ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, "application/vnd.android.package-archive")
            put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
        }) ?: throw IOException("Could not save there")
        try {
            (to.openOutputStream(item, "wt") ?: throw IOException()).use { out -> file.inputStream().use { it.copyTo(out, 1 shl 20) } }
        } catch (e: Exception) {
            to.delete(item, null, null)
            throw IOException("Could not save there", e)
        }
    }

    /** Where the person allows this app to install things. */
    fun allow(context: Context) = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))

    /** What the system says about the installation. Not reachable for other apps. */
    class Answer : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                @Suppress("DEPRECATION")
                val ask = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
                context.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                return
            }
            if (status == PackageInstaller.STATUS_SUCCESS) return
            val why = if (status == PackageInstaller.STATUS_FAILURE_ABORTED) null else intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
            val then = told
            told = null
            Handler(Looper.getMainLooper()).post { then?.invoke(why) }
        }
    }
}
