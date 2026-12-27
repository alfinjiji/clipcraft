package dev.clipcraft.clipcraft

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Bundle

/**
 * Takes what other apps share or open and passes it to the one main screen. Without it, Android
 * would put a second main screen into the other app's task, and both would use the same engine.
 */
class Receive : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val all = offered(intent)
        val to = Intent(this, MainActivity::class.java)
        // The main screen wherever it is, with nothing above it.
        to.flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        if (all.isNotEmpty()) {
            to.action = MainActivity.TAKE
            // Only the places of the files go on, and the permission to read them.
            to.clipData = ClipData.newRawUri(null, all[0]).apply { all.drop(1).forEach { addItem(ClipData.Item(it)) } }
            to.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        // Fails if the other app may not read them itself; then there is nothing to take.
        runCatching { startActivity(to) }
        finish()
    }

    /** Other apps can send anything: only what they offer as `content` is taken, never a path. */
    private fun offered(intent: Intent): List<Uri> = runCatching {
        @Suppress("DEPRECATION")
        when (intent.action) {
            Intent.ACTION_VIEW -> listOf(intent.data)
            Intent.ACTION_SEND -> listOf(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))
            Intent.ACTION_SEND_MULTIPLE -> intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
            else -> emptyList()
        }
    }.getOrDefault(emptyList()).filterNotNull().filter { it.scheme == "content" }.take(100)
}
