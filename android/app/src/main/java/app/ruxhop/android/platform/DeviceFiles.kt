package app.ruxhop.android.platform

import android.content.ClipboardManager
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.core.Transfer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File

internal data class StagedFile(val file: File, val name: String, val size: Long)

internal class DeviceFiles(private val context: Context, private val inbox: File) {
    private val content = context.contentResolver
    private val stagingRoot = File(context.cacheDir, "outgoing")

    fun newBatch(): File {
        if (!stagingRoot.isDirectory && !stagingRoot.mkdirs()) throw RuxHopFailure("file")
        return kotlin.io.path.createTempDirectory(stagingRoot.toPath(), "batch-").toFile()
    }

    suspend fun stage(files: List<Uri>, batch: File): List<StagedFile> = withContext(Dispatchers.IO) {
        if (files.isEmpty() || files.size > 500) throw RuxHopFailure("limit")
        files.mapIndexed { index, uri ->
            currentCoroutineContext().ensureActive()
            if (uri.scheme != "content" || uri.authority == AUTHORITY) throw RuxHopFailure("file")
            val name = filename(uri)
            val file = File(batch, index.toString())
            val stream = content.openInputStream(uri) ?: throw RuxHopFailure("file")
            stream.use { input ->
                file.outputStream().use { output ->
                    val buffer = ByteArray(128 * 1024)
                    var size = 0L
                    while (true) {
                        currentCoroutineContext().ensureActive()
                        val read = input.read(buffer)
                        if (read < 0) break
                        size += read
                        if (size > MAX_FILE) throw RuxHopFailure("limit")
                        output.write(buffer, 0, read)
                    }
                }
            }
            StagedFile(file, name, file.length())
        }
    }

    private fun filename(uri: Uri): String {
        val cursor = content.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        val fallback = context.getString(app.ruxhop.android.R.string.shared_file) +
            (MimeTypeMap.getSingleton().getExtensionFromMimeType(content.getType(uri))?.let { "." + it } ?: "")
        val raw = cursor?.use { if (it.moveToFirst()) it.getString(0) else null }
        val safe = (raw ?: fallback).substringAfterLast('/').substringAfterLast('\\')
            .filterNot { it.isISOControl() }.trim()
        if (safe.isEmpty() || safe == "." || safe == ".." ||
            safe.toByteArray().size > 255 || safe.any { it in "<>:\"|?*" }
        ) {
            throw RuxHopFailure("name")
        }
        return safe
    }

    suspend fun export(item: Transfer, destination: Uri) = withContext(Dispatchers.IO) {
        val file = received(item)
        val output = content.openOutputStream(destination, "w") ?: throw RuxHopFailure("file")
        output.use { dst -> file.inputStream().use { it.copyTo(dst) } }
    }

    fun share(item: Transfer, chooserTitle: String): Intent {
        val file = received(item)
        val uri = FileProvider.getUriForFile(context, AUTHORITY, file)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = content.getType(uri) ?: "application/octet-stream"
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = ClipData.newUri(content, item.name, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        return Intent.createChooser(send, chooserTitle)
    }

    private fun received(item: Transfer): File {
        val file = item.path?.let(::File)?.canonicalFile ?: throw RuxHopFailure("file")
        if (!item.incoming || item.status != "done" ||
            !file.toPath().startsWith(inbox.canonicalFile.toPath()) || !file.isFile
        ) {
            throw RuxHopFailure("file")
        }
        return file
    }

    suspend fun clipboardImage(uri: Uri): ClipboardImage = withContext(Dispatchers.IO) {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        content.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) throw RuxHopFailure("file")
        var sample = 1
        while (bounds.outWidth / sample > 1600 || bounds.outHeight / sample > 1600) sample *= 2
        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val bitmap = content.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
            ?: throw RuxHopFailure("file")
        try {
            val output = ByteArrayOutputStream()
            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, output)) throw RuxHopFailure("file")
            if (output.size() > MAX_CLIPBOARD_IMAGE) throw RuxHopFailure("limit")
            ClipboardImage(output.toByteArray(), bitmap.width, bitmap.height)
        } finally {
            bitmap.recycle()
        }
    }

    suspend fun copyImage(bytes: ByteArray, description: String) {
        if (bytes.size > MAX_CLIPBOARD_IMAGE) throw RuxHopFailure("limit")
        val uri = withContext(Dispatchers.IO) {
            val folder = File(context.cacheDir, "shared-clipboard")
            if (!folder.isDirectory && !folder.mkdirs()) throw RuxHopFailure("file")
            val image = File.createTempFile("clipboard-", ".png", folder)
            image.writeBytes(bytes)
            folder.listFiles().orEmpty().filter { it != image && System.currentTimeMillis() - it.lastModified() > DAY_MS }
                .forEach { it.delete() }
            FileProvider.getUriForFile(context, AUTHORITY, image)
        }
        context.getSystemService(ClipboardManager::class.java)
            .setPrimaryClip(ClipData.newUri(content, description, uri))
    }

    private companion object {
        const val AUTHORITY = "app.ruxhop.android.files"
        const val MAX_FILE = 128L * 1024 * 1024 * 1024
        const val MAX_CLIPBOARD_IMAGE = 10 * 1024 * 1024
        const val DAY_MS = 24 * 60 * 60 * 1000L
    }
}

internal data class ClipboardImage(val png: ByteArray, val width: Int, val height: Int)
