package dev.clipcraft.clipcraft

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Build
import android.provider.MediaStore
import java.io.ByteArrayOutputStream

/** The apps on this phone from which videos and photos can be chosen. */
object Galleries {
    private const val PICKER = "picker"

    /** For each app: its package, the screen to open, how it is asked, its name and its icon. */
    fun all(context: Context): List<List<Any>> {
        val from = context.packageManager
        val found = mutableListOf<List<Any>>()
        if (own().resolveActivity(from) != null) found += listOf("", "", PICKER, "", ByteArray(0))
        val seen = mutableSetOf(context.packageName)
        // A gallery that answers to both opens its albums for the first.
        for (action in listOf(Intent.ACTION_PICK, Intent.ACTION_GET_CONTENT)) {
            for (kind in listOf("image", "video")) {
                @Suppress("DEPRECATION")
                for (app in from.queryIntentActivities(intent(action, kind), 0)) {
                    val a = app.activityInfo
                    // The system's own chooser and its files are offered by themselves.
                    if (!a.exported || a.packageName.contains("documentsui") || a.packageName.contains("providers.media") || !seen.add(a.packageName)) continue
                    val icon = runCatching { png(context, app.activityInfo.applicationInfo.packageName) }.getOrDefault(ByteArray(0))
                    found += listOf(a.packageName, a.name, action, a.applicationInfo.loadLabel(from).toString(), icon)
                }
            }
        }
        return found
    }

    /** Asks one of them. [kind] is `both`, `video` or `image`. */
    fun ask(app: String, screen: String, action: String, kind: String): Intent {
        val i = if (action == PICKER) own().apply {
            if (kind != "both") type = "$kind/*"
            putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) MediaStore.getPickImagesMaxLimit() else 100)
        } else intent(if (action == Intent.ACTION_PICK) action else Intent.ACTION_GET_CONTENT, kind).apply {
            component = ComponentName(app, screen)
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
        return i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }

    /** The chooser of newer Androids, which shows videos and photos and nothing else. */
    private fun own() = Intent("android.provider.action.PICK_IMAGES")

    private fun intent(action: String, kind: String): Intent {
        val main = if (kind == "video") "video/*" else "image/*"
        val i = Intent(action)
        if (action == Intent.ACTION_PICK) {
            i.setDataAndType(if (kind == "video") MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI, main)
        } else {
            i.addCategory(Intent.CATEGORY_OPENABLE).type = main
        }
        if (kind == "both") i.putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("image/*", "video/*"))
        return i
    }

    private fun png(context: Context, app: String): ByteArray {
        val icon = context.packageManager.getApplicationIcon(app)
        val side = 144
        val bitmap = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        icon.setBounds(0, 0, side, side)
        icon.draw(Canvas(bitmap))
        return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }
}
