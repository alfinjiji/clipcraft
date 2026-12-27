package dev.clipcraft.clipcraft

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.File
import java.io.IOException

/** Project files in a folder that the person chose, on the phone or in another app's storage. */
object Folders {
    private const val ENDING = ".clipcraft"
    private const val FOLDER = "ClipCraft "

    /** The chosen folder as something that can be read and written in. */
    fun top(tree: Uri): Uri = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

    fun make(context: Context, inside: Uri, name: String): Uri =
        DocumentsContract.createDocument(context.contentResolver, inside, Document.MIME_TYPE_DIR, name)
            ?: throw IOException("Could not save there")

    /** Copies a file there. Nothing half written stays. */
    fun put(context: Context, inside: Uri, from: File) {
        val to = DocumentsContract.createDocument(context.contentResolver, inside, "application/octet-stream", from.name)
            ?: throw IOException("Could not save there")
        try {
            val out = context.contentResolver.openOutputStream(to, "wt") ?: throw IOException("Could not save there")
            out.use { o -> from.inputStream().use { it.copyTo(o, 1 shl 20) } }
        } catch (e: Exception) {
            runCatching { DocumentsContract.deleteDocument(context.contentResolver, to) }
            throw IOException("Could not save there", e)
        }
    }

    /** The project files in it, each as where and name; or if it has none, those of the newest save inside. */
    fun list(context: Context, folder: Uri): List<List<String>> {
        val here = children(context, folder)
        val found = files(here)
        if (found.isNotEmpty()) return found
        val saves = here.filter { it.third && it.second.startsWith(FOLDER) }.sortedByDescending { it.second }
        return saves.take(20).firstNotNullOfOrNull { s -> files(children(context, s.first)).ifEmpty { null } }.orEmpty()
    }

    private fun files(all: List<Triple<Uri, String, Boolean>>) =
        all.filter { !it.third && it.second.endsWith(ENDING, ignoreCase = true) }
            .sortedBy { it.second.lowercase() }
            .map { listOf(it.first.toString(), it.second.dropLast(ENDING.length)) }

    private fun children(context: Context, folder: Uri): List<Triple<Uri, String, Boolean>> {
        val all = DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getDocumentId(folder))
        val of = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE)
        val found = mutableListOf<Triple<Uri, String, Boolean>>()
        context.contentResolver.query(all, of, null, null, null)?.use {
            while (it.moveToNext() && found.size < 5_000) {
                val id = it.getString(0) ?: continue
                val name = it.getString(1).orEmpty().take(200)
                found += Triple(DocumentsContract.buildDocumentUriUsingTree(folder, id), name, it.getString(2) == Document.MIME_TYPE_DIR)
            }
        }
        return found
    }
}
