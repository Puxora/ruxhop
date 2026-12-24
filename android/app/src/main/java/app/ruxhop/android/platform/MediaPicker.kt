package app.ruxhop.android.platform

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.provider.MediaStore
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.annotation.StringRes
import app.ruxhop.android.R

internal enum class TransferMedia(val type: PickVisualMedia.VisualMediaType, @param:StringRes val label: Int) {
    All(PickVisualMedia.ImageAndVideo, R.string.send_photos),
    Photos(PickVisualMedia.ImageOnly, R.string.send_photos_only),
    Videos(PickVisualMedia.VideoOnly, R.string.send_videos_only),
}

internal fun availableTransferMedia(context: Context): List<TransferMedia> {
    if (PickVisualMedia.isPhotoPickerAvailable(context)) return listOf(TransferMedia.All)
    val albumTypes = listOf(TransferMedia.Photos, TransferMedia.Videos)
    return if (albumTypes.any { legacyAlbumIntent(context, it.type, multiple = true) != null }) {
        albumTypes
    } else {
        listOf(TransferMedia.All)
    }
}

internal class PickTransferMedia : PickMultipleVisualMedia() {
    override fun createIntent(context: Context, input: PickVisualMediaRequest): Intent {
        if (!PickVisualMedia.isPhotoPickerAvailable(context)) {
            legacyAlbumIntent(context, input.mediaType, multiple = true)?.let { return it }
        }
        return super.createIntent(context, input)
    }
}

internal class PickClipboardImage : PickVisualMedia() {
    override fun createIntent(context: Context, input: PickVisualMediaRequest): Intent {
        if (!PickVisualMedia.isPhotoPickerAvailable(context)) {
            legacyAlbumIntent(context, input.mediaType, multiple = false)?.let { return it }
        }
        return super.createIntent(context, input)
    }
}

private fun legacyAlbumIntent(
    context: Context,
    type: PickVisualMedia.VisualMediaType,
    multiple: Boolean,
): Intent? {
    val (collection, mimeType) = when (type) {
        PickVisualMedia.ImageOnly -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to "image/*"
        PickVisualMedia.VideoOnly -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to "video/*"
        else -> return null
    }
    val intent = Intent(Intent.ACTION_PICK)
        .setDataAndType(collection, mimeType)
        .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
    val gallery = context.packageManager.queryIntentActivities(
        intent,
        PackageManager.MATCH_DEFAULT_ONLY or PackageManager.MATCH_SYSTEM_ONLY,
    ).firstOrNull()?.activityInfo ?: return null
    return intent.setClassName(gallery.packageName, gallery.name)
}
