package dev.clipcraft.clipcraft

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ContentUris
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.PowerManager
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
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID
import kotlin.concurrent.thread

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        Problems.watch(applicationContext)
        Native.prepare(this)
        returning = savedInstanceState != null
        // What was shared arrives once, not again when the app comes back.
        if (!returning && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) receive(intent)
        lost = savedInstanceState?.getString(FILMED)?.let(Uri::parse)
        super.onCreate(savedInstanceState)
    }

    /** Whether the system had ended the app behind another one, and the person now comes back to it. */
    private var returning = false

    /** What another app shared or asked to open. */
    private var arrived = emptyList<Uri>()

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receive(intent)
        if (arrived.isNotEmpty()) runner?.invokeMethod("arrived", null)
    }

    /** What [Receive] passed on. Other apps can start this screen, too, so it is checked here again. */
    private fun receive(intent: Intent) {
        if (intent.action != TAKE) return
        val all = intent.clipData ?: return
        arrived = List(all.itemCount.coerceAtMost(100)) { all.getItemAt(it).uri }.filterNotNull().filter { it.scheme == "content" }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        (filmed?.second ?: lost)?.let { outState.putString(FILMED, it.toString()) }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // An export that an interface before this one began has ended with it.
        ExportNotice.show(this, "", null)
        val channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "clipcraft/preview")
        runner = channel
        power().addThermalStatusListener(mainExecutor, heat)
        channel.setMethodCallHandler { call, result ->
                when (call.method) {
                    "attach" -> result.success(Native.attach(flutterEngine.renderer))
                    "paths" -> result.success(listOf(filesDir.path, cacheDir.path))
                    "awake" -> {
                        val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
                        if (call.arguments == true) window.addFlags(flag) else window.clearFlags(flag)
                        result.success(null)
                    }
                    "playing" -> {
                        if (call.arguments == true) sound.begin(this) else sound.end(this)
                        result.success(null)
                    }
                    "exporting" -> {
                        val (title, percent) = call.arguments as List<*>
                        if (percent != null) mayTell()
                        ExportNotice.show(this, title as String, percent as Int?)
                        result.success(null)
                    }
                    "returning" -> {
                        result.success(returning)
                        returning = false
                    }
                    "take_arrived" -> {
                        val all = arrived
                        arrived = emptyList()
                        if (all.isEmpty()) result.success(null) else copyIn(all, result)
                    }
                    "folder" -> choose(result, FOLDER, Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)) { result.success(Folders.top(it.first()).toString()) }
                    "new_folder" -> {
                        val (inside, name) = (call.arguments as List<*>).map { it as String }
                        answer(result) { Folders.make(this, Uri.parse(inside), name).toString() }
                    }
                    "put" -> {
                        val (inside, file) = (call.arguments as List<*>).map { it as String }
                        answer(result) { Folders.put(this, Uri.parse(inside), File(file)) }
                    }
                    "saved" -> answer(result) { Folders.list(this, Uri.parse(call.arguments as String)) }
                    "take_saved" -> copyIn(listOf(Uri.parse(call.arguments as String)), result)
                    "install" -> answer(result) {
                        Updates.install(applicationContext, File(call.arguments as String)) { runner?.invokeMethod("not_installed", it) }
                    }
                    "may_install" -> result.success(packageManager.canRequestPackageInstalls())
                    "allow_installing" -> {
                        runCatching { startActivity(Updates.allow(this)) }
                        result.success(null)
                    }
                    "problems" -> answer(result) { Problems.report(this) }
                    "share_text" -> {
                        val wish = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, call.arguments as String)
                        startActivity(Intent.createChooser(wish, null))
                        result.success(null)
                    }
                    "stop_copying" -> {
                        copying = false
                        result.success(null)
                    }
                    "microphone" -> microphone(result)
                    "pick" -> choose(result, PICK, Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "*/*"
                        val kinds = (call.arguments as List<*>).filterIsInstance<String>()
                        putExtra(Intent.EXTRA_MIME_TYPES, kinds.toTypedArray())
                        // Whoever takes any kind of file takes only one.
                        putExtra(Intent.EXTRA_ALLOW_MULTIPLE, "*/*" !in kinds)
                    }) { copyIn(it, result) }
                    "galleries" -> answer(result) { Galleries.all(this) }
                    "pick_from" -> {
                        val (app, screen, action, kind) = (call.arguments as List<*>).map { it as String }
                        choose(result, PICK, Galleries.ask(app, screen, action, kind)) { copyIn(it, result) }
                    }
                    "pictures_access" -> pictures(call.arguments == true, result)
                    "pictures" -> answer(result) { Pictures.list(this) }
                    "picture_small" -> {
                        val (at, side) = call.arguments as List<*>
                        val uri = Uri.parse(at as String)
                        if (!Pictures.isListed(uri)) result.success(null)
                        else Pictures.workers.execute {
                            // Damaged files have none.
                            val small = runCatching { Pictures.small(applicationContext, uri, (side as Int).coerceIn(64, 512)) }.getOrNull()
                            runOnUiThread { result.success(small) }
                        }
                    }
                    "take_pictures" -> {
                        val all = (call.arguments as List<*>).map { Uri.parse(it as String) }
                        if (all.isEmpty() || !all.all(Pictures::isListed)) result.error("files", "That file could not be opened", null)
                        else copyIn(all, result)
                    }
                    "app_settings" -> {
                        runCatching { startActivity(Pictures.settings(this)) }
                        result.success(null)
                    }
                    "songs" -> songs(result)
                    "take_song" -> {
                        val uri = Uri.parse(call.arguments as String)
                        // Only what the list of songs named, never a file of the app itself.
                        if (uri.scheme != "content" || uri.authority != MediaStore.AUTHORITY) result.error("files", "That file could not be opened", null)
                        else copyIn(listOf(uri), result)
                    }
                    "film" -> film(result)
                    "screen_start" -> screen(call.arguments == true, result)
                    "screen_running" -> result.success(ScreenRecorder.running)
                    "screen_stop" -> ScreenRecorder.finish(this, call.arguments == true) { result.success(it) }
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
                    "pass_on" -> result.success(passOn(call.arguments == true))
                    else -> result.notImplemented()
                }
            }
    }

    private var runner: MethodChannel? = null

    private val sound = SoundTurn { runner?.invokeMethod("quiet", null) }

    private fun power() = getSystemService(PowerManager::class.java)

    /** Before the phone slows everything down, the preview gets lighter. */
    private val heat = PowerManager.OnThermalStatusChangedListener { status ->
        val level = when {
            status >= PowerManager.THERMAL_STATUS_SEVERE -> 2
            status >= PowerManager.THERMAL_STATUS_MODERATE -> 1
            else -> 0
        }
        runner?.invokeMethod("heat", level)
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        // That only says that another app came to the front, such as the file chooser.
        if (level == TRIM_MEMORY_UI_HIDDEN) return
        runner?.invokeMethod("memory", null)
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        power().removeThermalStatusListener(heat)
        sound.end(this)
        runner = null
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

    private var seeing: MethodChannel.Result? = null

    /** Whether the videos and photos may be listed: `all`, `some` or `none`. Asks for it first with [ask]. */
    private fun pictures(ask: Boolean, result: MethodChannel.Result) {
        if (!ask || Pictures.access(this) == "all") return result.success(Pictures.access(this))
        seeing?.success(Pictures.access(this))
        seeing = result
        requestPermissions(Pictures.needed(), PICTURES)
    }

    private var listing: MethodChannel.Result? = null

    /** The songs on this phone, or null if the person does not allow that. */
    private fun songs(result: MethodChannel.Result) {
        val needed = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE
        if (checkSelfPermission(needed) == PackageManager.PERMISSION_GRANTED) return answer(result) { songList() }
        listing?.success(null)
        listing = result
        requestPermissions(arrayOf(needed), SONGS)
    }

    private fun songList(): List<List<Any>> {
        val all = MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL)
        val of = arrayOf(MediaStore.Audio.Media._ID, MediaStore.Audio.Media.TITLE, MediaStore.Audio.Media.ARTIST, MediaStore.Audio.Media.DURATION)
        val found = mutableListOf<List<Any>>()
        contentResolver.query(all, of, "${MediaStore.Audio.Media.IS_MUSIC} != 0", null, "${MediaStore.Audio.Media.TITLE} COLLATE NOCASE")?.use {
            while (it.moveToNext() && found.size < 20_000) {
                val by = it.getString(2).orEmpty().takeIf { a -> a != MediaStore.UNKNOWN_STRING }.orEmpty()
                found += listOf(ContentUris.withAppendedId(all, it.getLong(0)).toString(), it.getString(1).orEmpty(), by, it.getLong(3))
            }
        }
        return found
    }

    private var askedToTell = false

    /** Asks once whether an export may show how far it is. It goes on whatever the answer. */
    private fun mayTell() {
        if (askedToTell || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        askedToTell = true
        // While something else is asked, this would be refused.
        if (asking != null || showing != null) return
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), EXPORT_NOTES)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        if (requestCode == NOTES) return askForScreen()
        if (requestCode == EXPORT_NOTES) return
        if (requestCode == PICTURES) {
            seeing?.success(Pictures.access(this))
            seeing = null
            return
        }
        if (requestCode == SONGS) {
            val result = listing ?: return
            listing = null
            return if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) answer(result) { songList() } else result.success(null)
        }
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

    private var filmed: Pair<MethodChannel.Result, Uri>? = null

    /** What the camera was to write into when the system ended this activity behind it. */
    private var lost: Uri? = null

    /** Lets the phone's own camera write into a video of ours, which needs no permission. It stays in the gallery. */
    private fun film(result: MethodChannel.Result) {
        filmed?.first?.success(null)
        filmed = null
        val name = "Film " + SimpleDateFormat("yyyy-MM-dd HH-mm-ss", Locale.ROOT).format(Date()) + ".mp4"
        val to = try {
            contentResolver.insert(
                MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
                ContentValues().apply {
                    put(MediaStore.MediaColumns.DISPLAY_NAME, name)
                    put(MediaStore.MediaColumns.MIME_TYPE, "video/mp4")
                    put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_MOVIES}/ClipCraft")
                },
            )
        } catch (e: Exception) {
            null
        } ?: return result.error("film", "The gallery cannot take a video", null)
        filmed = result to to
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(Intent(MediaStore.ACTION_VIDEO_CAPTURE).apply {
                putExtra(MediaStore.EXTRA_OUTPUT, to)
                clipData = ClipData.newRawUri(null, to)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            }, FILM)
        } catch (e: ActivityNotFoundException) {
            filmed = null
            contentResolver.delete(to, null, null)
            result.error("film", "This phone has no camera app", null)
        }
    }

    private var showing: Pair<MethodChannel.Result, Boolean>? = null

    /** Asks whether the screen may be recorded, then begins. The answer is false if the person said no. */
    private fun screen(sound: Boolean, result: MethodChannel.Result) {
        showing?.first?.success(false)
        showing = result to sound
        // Only for the button in the notification; recording works without.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), NOTES)
        }
        askForScreen()
    }

    private fun askForScreen() {
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent(), SCREEN)
        } catch (e: ActivityNotFoundException) {
            showing?.first?.error("screen", "This phone cannot record its screen", null)
            showing = null
        }
    }

    @Deprecated("FlutterActivity is a plain activity, so this is the available way")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == FILM) {
            val (result, uri) = filmed ?: run {
                // Nobody waits for it any more. A video stays in the gallery, an empty entry does not.
                if (resultCode != RESULT_OK) lost?.let { contentResolver.delete(it, null, null) }
                lost = null
                return
            }
            filmed = null
            if (resultCode == RESULT_OK) return copyIn(listOf(uri), result)
            contentResolver.delete(uri, null, null)
            return result.success(null)
        }
        if (requestCode == SCREEN) {
            val (result, sound) = showing ?: return
            showing = null
            if (resultCode != RESULT_OK || data == null) return result.success(false)
            return ScreenRecorder.start(this, data, sound) { error ->
                if (error == null) result.success(true) else result.error("screen", error, null)
            }
        }
        if (requestCode !in listOf(PICK, READ, WRITE, FOLDER)) {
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
                done.fold({ result.success(it.takeIf { x -> x != Unit }) }, { result.error("files", it.message ?: "The file could not be used", null) })
            }
        }
    }

    @Volatile private var copying = false

    /** Copies chosen files to media/<id>/<name>. The engine removes copies no project uses. */
    private fun copyIn(uris: List<Uri>, result: MethodChannel.Result) = answer(result) {
        val made = mutableListOf<File>()
        val all = uris.sumOf { sizeOf(it) }
        var done = 0L
        var told = -1
        copying = true
        try {
            uris.map { uri ->
                val folder = File(filesDir, "media/${UUID.randomUUID().toString().replace("-", "")}")
                if (!folder.mkdirs()) throw IOException("Could not store the file")
                made += folder
                val to = File(folder, nameOf(uri))
                contentResolver.openInputStream(uri).use { from ->
                    from ?: throw IOException("That file could not be opened")
                    to.outputStream().use { out ->
                        val part = ByteArray(1 shl 20)
                        while (true) {
                            val n = from.read(part)
                            if (n < 0) break
                            if (!copying) throw InterruptedException()
                            out.write(part, 0, n)
                            done += n
                            val percent = if (all > 0) (done * 100 / all).coerceAtMost(100).toInt() else 0
                            if (percent != told) {
                                told = percent
                                runOnUiThread { runner?.invokeMethod("copying", percent) }
                            }
                        }
                    }
                }
                to.path
            }
        } catch (e: Exception) {
            made.forEach { it.deleteRecursively() }
            if (e is InterruptedException) return@answer null
            val full = filesDir.usableSpace < 50L shl 20
            throw IOException(if (full) "There is not enough free space" else "That file could not be copied", e)
        }
    }

    /** How large another app says a file is; 0 if it does not. */
    private fun sizeOf(uri: Uri): Long = runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use {
            if (it.moveToFirst() && !it.isNull(0)) it.getLong(0).coerceAtLeast(0) else 0
        }
    }.getOrNull() ?: 0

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
            listOf(nameOf(uri), out.toByteArray())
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

    /** What was published last, and its kind. */
    private var latest: Pair<Uri, String>? = null

    /** Shows it in another app, or offers the apps that can send it. False if there is none. */
    private fun passOn(open: Boolean): Boolean {
        val (item, type) = latest ?: return false
        val wish = if (open) {
            Intent(Intent.ACTION_VIEW).setDataAndType(item, type)
        } else {
            Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, item)
        }
        // Only this file, and only for the app that is chosen.
        wish.clipData = ClipData.newRawUri(null, item)
        wish.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return try {
            startActivity(if (open) wish else Intent.createChooser(wish, null))
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
    }

    /** Moves a finished export to where the phone keeps such files, which needs no storage permission. */
    private fun publish(file: File, result: MethodChannel.Result) = thread {
        val on = MediaStore.VOLUME_EXTERNAL_PRIMARY
        val (type, place, collection) = when (file.extension) {
            "gif" -> Triple("image/gif", Environment.DIRECTORY_PICTURES, MediaStore.Images.Media.getContentUri(on))
            "png" -> Triple("image/png", Environment.DIRECTORY_PICTURES, MediaStore.Images.Media.getContentUri(on))
            "wav" -> Triple("audio/x-wav", Environment.DIRECTORY_MUSIC, MediaStore.Audio.Media.getContentUri(on))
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
        var name = file.name
        val error = try {
            item = contentResolver.insert(collection, values) ?: throw IOException("no gallery")
            contentResolver.openOutputStream(item)?.use { out -> file.inputStream().use { it.copyTo(out, 1 shl 20) } }
                ?: throw IOException("no gallery")
            contentResolver.update(item, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
            // The gallery renames a file whose name is taken, so ask what it is called now.
            runCatching {
                contentResolver.query(item, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)?.use {
                    if (it.moveToFirst()) name = it.getString(0) ?: name
                }
            }
            file.delete()
            null
        } catch (e: Exception) {
            item?.let { contentResolver.delete(it, null, null) }
            e.message ?: "unknown error"
        }
        runOnUiThread {
            if (error == null) latest = item!! to type
            if (error == null) result.success("$folder/$name") else result.error("publish", error, null)
        }
    }

    companion object {
        const val TAKE = "dev.clipcraft.TAKE"
        private const val FILMED = "filmed"
        private const val PICK = 71
        private const val READ = 72
        private const val FILM = 75
        private const val WRITE = 73
        private const val MICROPHONE = 74
        private const val SCREEN = 76
        private const val NOTES = 77
        private const val EXPORT_NOTES = 78
        private const val SONGS = 79
        private const val FOLDER = 80
        private const val PICTURES = 81
    }
}
