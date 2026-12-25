package dev.clipcraft.clipcraft

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.Surface
import androidx.annotation.Keep
import io.flutter.view.TextureRegistry

/** The engine's preview, shown through one Flutter texture. Used on the main thread. */
object Native {
    init {
        System.loadLibrary("clipcraft_engine")
        System.loadLibrary("preview")
    }

    private val main = Handler(Looper.getMainLooper())
    private var ready = false
    private var producer: TextureRegistry.SurfaceProducer? = null
    private var width = 0
    private var height = 0

    @JvmStatic private external fun init(context: Context)
    @JvmStatic private external fun start()
    @JvmStatic private external fun setSurface(surface: Surface?, width: Int, height: Int)

    fun prepare(context: Context) {
        if (!ready) init(context.applicationContext)
        ready = true
    }

    fun attach(registry: TextureRegistry): Long {
        producer?.let { return it.id() }
        val made = registry.createSurfaceProducer()
        made.setCallback(object : TextureRegistry.SurfaceProducer.Callback {
            override fun onSurfaceAvailable() = show()
            override fun onSurfaceCleanup() = setSurface(null, 0, 0)
        })
        producer = made
        start()
        show()
        return made.id()
    }

    fun detach() {
        setSurface(null, 0, 0)
        producer?.release()
        producer = null
    }

    /** From the preview thread: frames now have this size. */
    @JvmStatic
    @Keep // Called by name from preview.cpp.
    fun onSize(w: Int, h: Int) {
        main.post {
            if (w != width || h != height) {
                width = w
                height = h
                producer?.setSize(w, h)
            }
            show()
        }
    }

    private fun show() {
        val surface = producer?.surface ?: return
        if (width > 0) setSurface(surface, width, height)
    }
}
