export interface SavedFile {
  name: string
  url: string
  blob: Blob
}

const mediaTypes: Record<string, string> = {
  jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif',
  webp: 'image/webp', avif: 'image/avif', heic: 'image/heic', heif: 'image/heif',
  bmp: 'image/bmp', tif: 'image/tiff', tiff: 'image/tiff', svg: 'image/svg+xml',
  mov: 'video/quicktime', mp4: 'video/mp4', m4v: 'video/x-m4v', webm: 'video/webm',
  pdf: 'application/pdf', txt: 'text/plain', csv: 'text/csv', zip: 'application/zip',
  mp3: 'audio/mpeg', wav: 'audio/wav', m4a: 'audio/mp4',
}

function appleMobile() {
  return /iPhone|iPad|iPod/i.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)
}

function shareFiles(items: SavedFile[]): File[] {
  const used = new Set<string>()
  return items.map(({ name, blob }) => {
    const dot = name.lastIndexOf('.')
    const ext = dot > 0 ? name.slice(dot) : ''
    const type = mediaTypes[ext.slice(1).toLowerCase()] || blob.type || 'application/octet-stream'
    let unique = name
    for (let n = 1; used.has(unique.toLowerCase()); n++) {
      unique = name.slice(0, name.length - ext.length) + ' (' + n + ')' + ext
    }
    used.add(unique.toLowerCase())
    // Keep the existing Blob backing, including OPFS files. No fetch/arrayBuffer
    // before share: Safari needs the user's gesture to still be active.
    return new File([blob], unique, { type })
  })
}

export function canOfferBatchSave() {
  return typeof navigator.share === 'function' && typeof navigator.canShare === 'function'
}

// The caller can send the user to individual downloads if the OS refuses a
// group. Never silently save just the last photo or retry after cancellation.
export async function saveFiles(items: SavedFile[]): Promise<'handled' | 'individual'> {
  if (!items.length) return 'individual'
  if (canOfferBatchSave() && (appleMobile() || items.length > 1)) {
    try {
      const files = shareFiles(items)
      if (navigator.canShare({ files })) {
        await navigator.share({ files })
        return 'handled'
      }
    } catch (err) {
      if (err && typeof err === 'object' && 'name' in err && err.name === 'AbortError') return 'handled'
    }
  }
  if (items.length > 1) return 'individual'
  const link = document.createElement('a')
  link.href = items[0].url
  link.download = items[0].name
  document.body.append(link)
  link.click()
  link.remove()
  return 'handled'
}
