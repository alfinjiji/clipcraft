package dev.clipcraft.clipcraft

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.Settings
import android.util.Size
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors

/** The videos and photos on this phone, for the app's own grid to choose several from. */
object Pictures {
    /** Small pictures are made a few at a time, so that scrolling fast does not start hundreds of threads. */
    val workers = Executors.newFixedThreadPool(4)!!

    /** What to ask the person for. Newer Androids let them allow only some pictures. */
    fun needed(): Array<String> = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE ->
            arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
        else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    }

    /** `all`, `some` or `none`. */
    fun access(context: Context): String {
        val has = needed().map { context.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
        return when {
            has[0] && has.getOrElse(1) { true } -> "all"
            has.any { it } -> "some"
            else -> "none"
        }
    }

    /** The newest first: where it is, whether it is a video, its milliseconds, album and name. */
    fun list(context: Context): List<List<Any>> {
        val all = MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL)
        val kind = MediaStore.Files.FileColumns.MEDIA_TYPE
        val video = MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO
        val image = MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE
        val of = arrayOf(
            MediaStore.MediaColumns._ID, kind, MediaStore.MediaColumns.DURATION,
            MediaStore.MediaColumns.BUCKET_DISPLAY_NAME, MediaStore.MediaColumns.DISPLAY_NAME,
        )
        val found = mutableListOf<List<Any>>()
        val order = "${MediaStore.MediaColumns.DATE_MODIFIED} DESC, ${MediaStore.MediaColumns._ID} DESC"
        context.contentResolver.query(all, of, "$kind IN ($video, $image)", null, order)?.use {
            while (it.moveToNext() && found.size < 30_000) {
                val film = it.getInt(1) == video
                val home = if (film) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL) else MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL)
                found += listOf(ContentUris.withAppendedId(home, it.getLong(0)).toString(), film, it.getLong(2), it.getString(3).orEmpty(), it.getString(4).orEmpty())
            }
        }
        return found
    }

    /** Whether the media library itself named this, so that nothing else is ever opened for the interface. */
    fun isListed(uri: Uri) = uri.scheme == "content" && uri.authority == MediaStore.AUTHORITY

    /** A small picture of one, as a JPEG. */
    fun small(context: Context, uri: Uri, side: Int): ByteArray {
        val bitmap = context.contentResolver.loadThumbnail(uri, Size(side, side), null)
        return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.JPEG, 82, it) }.toByteArray().also { bitmap.recycle() }
    }

    /** Where the person allows it after having refused. */
    fun settings(context: Context): Intent =
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))
}
