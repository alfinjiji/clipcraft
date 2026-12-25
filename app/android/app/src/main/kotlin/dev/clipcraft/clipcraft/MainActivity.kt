package dev.clipcraft.clipcraft

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.Locale
import java.util.UUID
import kotlin.concurrent.thread

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        Native.prepare(this)
        super.onCreate(savedInstanceState)
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "clipcraft/preview")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "attach" -> result.success(Native.attach(flutterEngine.renderer))
                    "paths" -> result.success(listOf(filesDir.path, cacheDir.path))
                    "awake" -> {
                        val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
                        if (call.arguments == true) window.addFlags(flag) else window.clearFlags(flag)
                        result.success(null)
                    }
                    "microphone" -> microphone(result)
                    "pick" -> choose(result, PICK, Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "*/*"
                        putExtra(Intent.EXTRA_MIME_TYPES, (call.arguments as List<*>).filterIsInstance<String>().toTypedArray())
                        putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                    }) { copyIn(it, result) }
                    "read" -> choose(result, READ, Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "*/*" // Few phones know a type for captions.
                    }) { read(it.first(), call.arguments as Int, result) }
                    "write" -> choose(result, WRITE, Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/x-subrip"
                        putExtra(Intent.EXTRA_TITLE, (call.arguments as List<*>)[0] as String)
                    }) { write(it.first(), (call.arguments as List<*>)[1] as ByteArray, result) }
                    "store" -> choose(result, WRITE, Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/octet-stream"
                        putExtra(Intent.EXTRA_TITLE, (call.arguments as List<*>)[0] as String)
                    }) { store(it.first(), File((call.arguments as List<*>)[1] as String), result) }
                    "speak" -> {
                        val (text, language, to) = (call.arguments as List<*>).map { it as String? }
                        speak(text!!, language, File(to!!), result)
                    }
                    "publish" -> publish(File(call.arguments as String), result)
                    else -> result.notImplemented()
                }
            }
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        Native.detach()
        super.cleanUpFlutterEngine(flutterEngine)
    }

    private var asking: MethodChannel.Result? = null

    private fun microphone(result: MethodChannel.Result) {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            return result.success(true)
        }
        asking?.success(false)
        asking = result
        requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MICROPHONE)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        if (requestCode != MICROPHONE) return super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        asking?.success(grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED)
        asking = null
    }

    private var waiting: Pair<MethodChannel.Result, (List<Uri>) -> Unit>? = null

    private fun choose(result: MethodChannel.Result, code: Int, intent: Intent, then: (List<Uri>) -> Unit) {
        waiting?.first?.success(null)
        waiting = result to then
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, code)
        } catch (e: ActivityNotFoundException) {
            waiting = null
            result.error("choose", "This phone has no file chooser", null)
        }
    }

    @Deprecated("FlutterActivity is a plain activity, so this is the available way")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode !in listOf(PICK, READ, WRITE)) {
            @Suppress("DEPRECATION")
            return super.onActivityResult(requestCode, resultCode, data)
        }
        val (result, then) = waiting ?: return
        waiting = null
        val clip = data?.clipData
        val uris = if (clip != null) List(clip.itemCount) { clip.getItemAt(it).uri } else listOfNotNull(data?.data)
        if (resultCode != RESULT_OK || uris.isEmpty()) result.success(null) else then(uris)
    }

    /** Runs slow work off the main thread and answers on it. */
    private fun answer(result: MethodChannel.Result, work: () -> Any?) {
        thread {
            val done = runCatching(work)
            runOnUiThread {
                done.fold({ result.success(it) }, { result.error("files", it.message ?: "The file could not be used", null) })
            }
        }
    }

    /** Copies chosen files to media/<id>/<name>. The engine removes copies no project uses. */
    private fun copyIn(uris: List<Uri>, result: MethodChannel.Result) = answer(result) {
        val made = mutableListOf<File>()
        try {
            uris.map { uri ->
                val folder = File(filesDir, "media/${UUID.randomUUID().toString().replace("-", "")}")
                if (!folder.mkdirs()) throw IOException("Could not store the file")
                made += folder
                val to = File(folder, nameOf(uri))
                contentResolver.openInputStream(uri).use { from ->
                    from ?: throw IOException("That file could not be opened")
                    to.outputStream().use { out -> from.copyTo(out, 1 shl 20) }
                }
                to.path
            }
        } catch (e: Exception) {
            made.forEach { it.deleteRecursively() }
            val full = filesDir.usableSpace < 50L shl 20
            throw IOException(if (full) "There is not enough free space" else "That file could not be copied", e)
        }
    }

    /** The name another app gives is only a label: it must not be able to choose a folder. */
    private fun nameOf(uri: Uri): String {
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }.orEmpty()
        return name.replace(Regex("[\\p{Cntrl}/\\\\]"), " ").trim(' ', '.').takeLast(80).ifEmpty { "media" }
    }

    /** Reads text aloud into a sound file with the phone's own voices. */
    private fun speak(text: String, language: String?, to: File, result: MethodChannel.Result) {
        var voice: TextToSpeech? = null
        var open = true
        fun finish(error: String?) = runOnUiThread {
            if (!open) return@runOnUiThread
            open = false
            voice?.shutdown()
            if (error == null) result.success(null) else result.error("speak", error, null)
        }
        voice = TextToSpeech(this) { status ->
            // The voice is assigned by the time a posted task runs.
            runOnUiThread {
                val v = voice
                val spoken = if (language == null) Locale.getDefault() else Locale.forLanguageTag(language)
                if (status != TextToSpeech.SUCCESS || v == null) {
                    finish("This phone has no voice for reading aloud")
                } else if (v.setLanguage(spoken) < TextToSpeech.LANG_AVAILABLE) {
                    finish("There is no voice for that language. Add one in the phone's text-to-speech settings")
                } else {
                    v.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                        override fun onStart(id: String?) {}
                        override fun onDone(id: String?) = finish(null)
                        @Deprecated("Older phones still call it")
                        override fun onError(id: String?) = finish("The text could not be read aloud")
                        override fun onError(id: String?, code: Int) = finish("The text could not be read aloud")
                    })
                    if (text.length > TextToSpeech.getMaxSpeechInputLength()) {
                        finish("That text is too long to read aloud")
                    } else if (v.synthesizeToFile(text, null, to, "reading") != TextToSpeech.SUCCESS) {
                        finish("The text could not be read aloud")
                    }
                }
            }
        }
    }

    private fun read(uri: Uri, limit: Int, result: MethodChannel.Result) = answer(result) {
        contentResolver.openInputStream(uri)?.use { from ->
            val out = ByteArrayOutputStream()
            val part = ByteArray(1 shl 16)
            while (true) {
                val n = from.read(part)
                if (n < 0) break
                out.write(part, 0, n)
                if (out.size() > limit) throw IOException("That file is too large")
            }
            out.toByteArray()
        }
    }

    private fun write(uri: Uri, bytes: ByteArray, result: MethodChannel.Result) = answer(result) {
        contentResolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } ?: throw IOException("Could not save there")
        true
    }

    private fun store(uri: Uri, from: File, result: MethodChannel.Result) = answer(result) {
        val out = contentResolver.openOutputStream(uri, "wt") ?: throw IOException("Could not save there")
        out.use { to -> from.inputStream().use { it.copyTo(to, 1 shl 20) } }
        true
    }

    /** Moves a finished export to where the phone keeps such files, which needs no storage permission. */
    private fun publish(file: File, result: MethodChannel.Result) = thread {
        val on = MediaStore.VOLUME_EXTERNAL_PRIMARY
        val (type, place, collection) = when (file.extension) {
            "gif" -> Triple("image/gif", Environment.DIRECTORY_PICTURES, MediaStore.Images.Media.getContentUri(on))
            "png" -> Triple("image/png", Environment.DIRECTORY_PICTURES, MediaStore.Images.Media.getContentUri(on))
            "m4a" -> Triple("audio/mp4", Environment.DIRECTORY_MUSIC, MediaStore.Audio.Media.getContentUri(on))
            else -> Triple("video/mp4", Environment.DIRECTORY_MOVIES, MediaStore.Video.Media.getContentUri(on))
        }
        val folder = "$place/ClipCraft"
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, type)
            put(MediaStore.MediaColumns.RELATIVE_PATH, folder)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        var item: Uri? = null
        val error = try {
            item = contentResolver.insert(collection, values) ?: throw IOException("no gallery")
            contentResolver.openOutputStream(item)?.use { out -> file.inputStream().use { it.copyTo(out) } }
                ?: throw IOException("no gallery")
            contentResolver.update(item, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
            file.delete()
            null
        } catch (e: Exception) {
            item?.let { contentResolver.delete(it, null, null) }
            e.message ?: "unknown error"
        }
        runOnUiThread {
            if (error == null) result.success("$folder/${file.name}") else result.error("publish", error, null)
        }
    }

    private companion object {
        const val PICK = 71
        const val READ = 72
        const val WRITE = 73
        const val MICROPHONE = 74
    }
}
