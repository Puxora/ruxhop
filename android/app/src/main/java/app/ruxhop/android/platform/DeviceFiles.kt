package app.ruxhop.android.platform

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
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
import java.util.Locale

internal data class StagedFile(
    val file: File,
    val name: String,
    val size: Long,
    val isImage: Boolean,
)

internal class DeviceFiles(private val context: Context, private val inbox: File) {
    private val content = context.contentResolver
    private val stagingRoot = File(context.cacheDir, "outgoing")

    fun newBatch(): File {
        if (!stagingRoot.isDirectory && !stagingRoot.mkdirs()) throw RuxHopFailure("file")
        return kotlin.io.path.createTempDirectory(stagingRoot.toPath(), "batch-").toFile()
    }

    suspend fun stage(
        files: List<Uri>,
        batch: File,
        onProgress: suspend (FilePreparation) -> Unit,
    ): List<StagedFile> = withContext(Dispatchers.IO) {
        if (files.isEmpty() || files.size > 500) throw RuxHopFailure("limit")
        files.mapIndexed { index, uri ->
            currentCoroutineContext().ensureActive()
            if (uri.scheme != "content" || uri.authority == AUTHORITY) throw RuxHopFailure("file")
            onProgress(FilePreparation(index + 1))
            val mime = content.getType(uri)
            val (name, total) = metadata(uri, mime)
            val progress = FilePreparation(index + 1, name, total = total)
            onProgress(progress)
            val file = File(batch, index.toString())
            val stream = content.openInputStream(uri) ?: throw RuxHopFailure("file")
            val size = stream.use { input ->
                file.outputStream().use { output ->
                    copyForSend(input, output, MAX_FILE) { copied ->
                        onProgress(progress.copy(copied = copied))
                    }
                }
            }
            StagedFile(file, name, size, mime?.startsWith("image/") == true)
        }
    }

    private fun metadata(uri: Uri, mime: String?): Pair<String, Long?> {
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        val cursor = try {
            content.query(uri, columns, null, null, null)
        } catch (_: IllegalArgumentException) {
            content.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        }
        var total: Long? = null
        val raw = cursor?.use {
            if (!it.moveToFirst()) return@use null
            val size = it.getColumnIndex(OpenableColumns.SIZE)
            if (size >= 0 && !it.isNull(size)) total = it.getLong(size).takeIf { value -> value > 0 }
            val display = it.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (display >= 0) it.getString(display) else null
        }
        val fallback = context.getString(app.ruxhop.android.R.string.shared_file) +
            (MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)?.let { ".$it" } ?: "")
        val safe = (raw ?: fallback).substringAfterLast('/').substringAfterLast('\\')
            .filterNot { it.isISOControl() }.trim()
        if (safe.isEmpty() || safe == "." || safe == ".." ||
            safe.toByteArray().size > 255 || safe.any { it in "<>:\"|?*" }
        ) {
            throw RuxHopFailure("name")
        }
        return safe to total
    }

    fun listInboxFiles(inboxPath: String? = null): List<File> {
        val dir = inboxPath?.takeIf { it.isNotBlank() }?.let(::File) ?: inbox
        if (!dir.isDirectory) return emptyList()
        return dir.listFiles()
            .orEmpty()
            .filter { it.isFile && !it.isHidden }
            .sortedByDescending { it.lastModified() }
    }

    fun resolveInboxFile(item: Transfer, inboxPath: String? = null): File? {
        if (!item.incoming || item.status != "done") return null
        val dir = (inboxPath?.takeIf { it.isNotBlank() }?.let(::File) ?: inbox).canonicalFile
        val byPath = item.path?.let(::File)?.canonicalFile
        if (byPath != null && byPath.toPath().startsWith(dir.toPath()) && byPath.isFile) {
            return byPath
        }
        val byName = File(dir, item.name).canonicalFile
        if (byName.toPath().startsWith(dir.toPath()) && byName.isFile) {
            return byName
        }
        return null
    }

    fun isMediaFile(file: File): Boolean {
        val ext = file.extension.lowercase(Locale.ROOT)
        if (ext.isEmpty()) return false
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: return false
        return mime.startsWith("image/") || mime.startsWith("video/")
    }

    fun isImageFile(file: File): Boolean {
        val ext = file.extension.lowercase(Locale.ROOT)
        if (ext.isEmpty()) return false
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: return false
        return mime.startsWith("image/") && mime != "image/svg+xml"
    }

    suspend fun export(item: Transfer, destination: Uri) = withContext(Dispatchers.IO) {
        exportFile(received(item), destination)
    }

    suspend fun exportFile(file: File, destination: Uri) = withContext(Dispatchers.IO) {
        val safeFile = validatedInboxFile(file)
        val output = content.openOutputStream(destination, "w") ?: throw RuxHopFailure("file")
        output.use { dst -> safeFile.inputStream().use { it.copyTo(dst) } }
    }

    fun share(item: Transfer, chooserTitle: String): Intent = shareFile(received(item), chooserTitle)

    fun shareFile(file: File, chooserTitle: String): Intent {
        val safeFile = validatedInboxFile(file)
        val uri = FileProvider.getUriForFile(context, AUTHORITY, safeFile)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = content.getType(uri) ?: "application/octet-stream"
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = ClipData.newUri(content, safeFile.name, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        return Intent.createChooser(send, chooserTitle)
    }

    suspend fun saveToGallery(file: File) = withContext(Dispatchers.IO) {
        val safeFile = validatedInboxFile(file)
        val ext = safeFile.extension.lowercase(Locale.ROOT)
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: throw RuxHopFailure("saveError")
        val isVideo = mime.startsWith("video/")
        val isImage = mime.startsWith("image/")
        if (!isImage && !isVideo) throw RuxHopFailure("saveError")

        val collection = if (isVideo) {
            if (Build.VERSION.SDK_INT >= 29) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            else MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        } else {
            if (Build.VERSION.SDK_INT >= 29) MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        }

        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, safeFile.name)
            put(MediaStore.MediaColumns.MIME_TYPE, mime)
            if (Build.VERSION.SDK_INT >= 29) {
                val baseDir = if (isVideo) Environment.DIRECTORY_MOVIES else Environment.DIRECTORY_PICTURES
                put(MediaStore.MediaColumns.RELATIVE_PATH, "$baseDir/RuxHop")
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
        }

        val target = content.insert(collection, values) ?: throw RuxHopFailure("saveError")
        try {
            content.openOutputStream(target)?.use { out ->
                safeFile.inputStream().use { input -> input.copyTo(out) }
            } ?: throw RuxHopFailure("saveError")
            if (Build.VERSION.SDK_INT >= 29) {
                val ready = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
                content.update(target, ready, null, null)
            }
        } catch (failure: Exception) {
            runCatching { content.delete(target, null, null) }
            throw RuxHopFailure("saveError")
        }
    }

    suspend fun savePngToGallery(png: ByteArray) = withContext(Dispatchers.IO) {
        val collection = if (Build.VERSION.SDK_INT >= 29) {
            MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        } else {
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        }
        val fileName = "RuxHop-${System.currentTimeMillis()}.png"
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, fileName)
            put(MediaStore.MediaColumns.MIME_TYPE, "image/png")
            if (Build.VERSION.SDK_INT >= 29) {
                put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/RuxHop")
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
        }
        val target = content.insert(collection, values) ?: throw RuxHopFailure("saveError")
        try {
            content.openOutputStream(target)?.use { out ->
                out.write(png)
            } ?: throw RuxHopFailure("saveError")
            if (Build.VERSION.SDK_INT >= 29) {
                val ready = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
                content.update(target, ready, null, null)
            }
        } catch (failure: Exception) {
            runCatching { content.delete(target, null, null) }
            throw RuxHopFailure("saveError")
        }
    }

    private fun received(item: Transfer): File {
        val file = item.path?.let(::File)?.canonicalFile ?: throw RuxHopFailure("file")
        if (!item.incoming || item.status != "done") throw RuxHopFailure("file")
        return validatedInboxFile(file)
    }

    private fun validatedInboxFile(file: File): File {
        val canonical = file.canonicalFile
        if (!canonical.toPath().startsWith(inbox.canonicalFile.toPath()) || !canonical.isFile) {
            throw RuxHopFailure("file")
        }
        return canonical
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

    fun decodeSampledBitmap(bytes: ByteArray, maxDim: Int = 900): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        while (bounds.outWidth / sample > maxDim || bounds.outHeight / sample > maxDim) sample *= 2
        val opts = BitmapFactory.Options().apply { inSampleSize = sample }
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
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

    suspend fun copyInboxImage(file: File) {
        val safeFile = withContext(Dispatchers.IO) { validatedInboxFile(file) }
        if (!isImageFile(safeFile)) throw RuxHopFailure("unsupported")
        if (safeFile.length() > MAX_HISTORY_IMAGE_BYTES) throw RuxHopFailure("limit")
        val uri = FileProvider.getUriForFile(context, AUTHORITY, safeFile)
        context.getSystemService(ClipboardManager::class.java)
            .setPrimaryClip(ClipData.newUri(content, safeFile.name, uri))
    }

    private companion object {
        const val AUTHORITY = "app.ruxhop.android.files"
        const val MAX_FILE = 128L * 1024 * 1024 * 1024
        const val MAX_CLIPBOARD_IMAGE = 10 * 1024 * 1024
        const val MAX_HISTORY_IMAGE_BYTES = 25 * 1024 * 1024
        const val DAY_MS = 24 * 60 * 60 * 1000L
    }
}

internal data class ClipboardImage(val png: ByteArray, val width: Int, val height: Int)
