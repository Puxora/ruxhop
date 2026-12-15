export const MAX_CLIPBOARD_IMAGE_BYTES = 10 * 1024 * 1024

export interface EncodedPng {
  bytes: Uint8Array
  dataUrl: string
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk))
  }
  return btoa(binary)
}

export async function blobToPng(blob: Blob): Promise<EncodedPng> {
  if (blob.type === 'image/png' && blob.size <= MAX_CLIPBOARD_IMAGE_BYTES) {
    const buffer = await blob.arrayBuffer()
    const bytes = new Uint8Array(buffer)
    return {
      bytes,
      dataUrl: `data:image/png;base64,${bytesToBase64(bytes)}`,
    }
  }

  const bitmap = await createImageBitmap(blob)
  try {
    const canvas = document.createElement('canvas')
    canvas.width = bitmap.width
    canvas.height = bitmap.height
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('file')
    ctx.drawImage(bitmap, 0, 0)
    const pngBlob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, 'image/png'),
    )
    if (!pngBlob) throw new Error('file')
    if (pngBlob.size > MAX_CLIPBOARD_IMAGE_BYTES) throw new Error('limit')
    const buffer = await pngBlob.arrayBuffer()
    const bytes = new Uint8Array(buffer)
    return {
      bytes,
      dataUrl: `data:image/png;base64,${bytesToBase64(bytes)}`,
    }
  } finally {
    bitmap.close()
  }
}
