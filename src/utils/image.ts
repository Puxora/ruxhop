export const MAX_CLIPBOARD_IMAGE_BYTES = 10 * 1024 * 1024
const MAX_HISTORY_WEB_IMAGE_BYTES = 25 * 1024 * 1024

const DESKTOP_COPYABLE_IMAGE_EXTS = new Set([
  'png',
  'jpg',
  'jpeg',
  'webp',
  'gif',
  'bmp',
  'tif',
  'tiff',
])

const WEB_COPYABLE_IMAGE_EXTS = new Set([
  'png',
  'jpg',
  'jpeg',
  'webp',
  'gif',
  'bmp',
  'avif',
])

function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.')
  if (dot <= 0 || dot === name.length - 1) return ''
  return name.slice(dot + 1).toLowerCase()
}

export function isDesktopCopyableImage(name: string): boolean {
  return DESKTOP_COPYABLE_IMAGE_EXTS.has(extensionOf(name))
}

export function isWebCopyableImage(name: string): boolean {
  return WEB_COPYABLE_IMAGE_EXTS.has(extensionOf(name))
}

export interface EncodedPng {
  bytes: Uint8Array
  dataUrl: string
}

async function renderBlobToPng(blob: Blob, maxBytes: number): Promise<Blob> {
  if (blob.size > maxBytes) throw new Error('limit')
  if (blob.type === 'image/png') return blob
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
    if (pngBlob.size > maxBytes) throw new Error('limit')
    return pngBlob
  } finally {
    bitmap.close()
  }
}

export async function copyImageBlobToClipboard(blob: Blob): Promise<void> {
  if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined') {
    throw new Error('copyFailed')
  }
  const pngPromise = renderBlobToPng(blob, MAX_HISTORY_WEB_IMAGE_BYTES)
  await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngPromise })])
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
