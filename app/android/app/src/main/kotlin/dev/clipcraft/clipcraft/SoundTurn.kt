package dev.clipcraft.clipcraft

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager

/**
 * While a film plays, other apps are quiet. When one of them needs to be heard, such as a call, or
 * headphones are pulled out, [stop] is called.
 */
class SoundTurn(private val stop: () -> Unit) {
    private val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                .build(),
        )
        // A short sound of another app only makes this one softer, which the system does itself.
        .setOnAudioFocusChangeListener {
            if (it == AudioManager.AUDIOFOCUS_LOSS || it == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) stop()
        }
        .build()

    private val unplugged = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = stop()
    }
    private var on = false

    fun begin(context: Context) {
        if (on) return
        on = true
        context.getSystemService(AudioManager::class.java).requestAudioFocus(request)
        // Only the system sends it.
        context.registerReceiver(unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
    }

    fun end(context: Context) {
        if (!on) return
        on = false
        context.getSystemService(AudioManager::class.java).abandonAudioFocusRequest(request)
        context.unregisterReceiver(unplugged)
    }
}
