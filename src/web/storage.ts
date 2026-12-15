export const MEMORY_FALLBACK_LIMIT = 96 * 1024 * 1024

const PART_DIR = 'relayleaf-part'
const DONE_DIR = 'relayleaf-done'
const PART_TTL_MS = 24 * 60 * 60 * 1000
const QUOTA_HEADROOM = 4 * 1024 * 1024

export interface CompletedReceive {
  url: string
  cleanup: () => Promise<void>
  opfs: boolean
}

export interface ReceiveSink {
  offset: number
  write: (chunk: Uint8Array) => Promise<void>
  closeWriter: () => Promise<void>
  read: (offset: number, length: number) => Promise<Uint8Array>
  commit: () => Promise<void>
  discard: () => Promise<void>
  pause: () => Promise<void>
}

interface MovableFileHandle extends FileSystemFileHandle {
  move?: (dest: FileSystemDirectoryHandle, newName?: string) => Promise<void>
}

interface IterableDirectoryHandle extends FileSystemDirectoryHandle {
  entries?: () => AsyncIterable<[string, FileSystemHandle]>
}

export function supportsOpfs(): boolean {
  return (
    typeof navigator !== 'undefined' &&
    typeof navigator.storage?.getDirectory === 'function' &&
    typeof FileSystemFileHandle !== 'undefined' &&
    typeof FileSystemFileHandle.prototype.createWritable === 'function'
  )
}

export async function cleanupStaleParts(): Promise<void> {
  if (!supportsOpfs()) return
  try {
    const root = await navigator.storage.getDirectory()
    const partDir = (await root.getDirectoryHandle(PART_DIR, {
      create: false,
    })) as IterableDirectoryHandle
    if (!partDir.entries) return
    const cutoff = Date.now() - PART_TTL_MS
    for await (const [entryName, handle] of partDir.entries()) {
      if (handle.kind !== 'file') continue
      try {
        const file = await (handle as FileSystemFileHandle).getFile()
        if (file.lastModified < cutoff) {
          await partDir.removeEntry(entryName)
        }
      } catch {
        // Skip locked or already removed entries
      }
    }
  } catch {
    // Directory does not exist yet or OPFS unavailable
  }
}

async function openOpfsSink(
  key: string,
  size: number,
  onComplete: (result: CompletedReceive) => void,
): Promise<ReceiveSink> {
  const root = await navigator.storage.getDirectory()
  const partDir = await root.getDirectoryHandle(PART_DIR, { create: true })
  const partName = `${key}.part`
  const partHandle = (await partDir.getFileHandle(partName, { create: true })) as MovableFileHandle

  const existing = await partHandle.getFile()
  const offset = existing.size > size ? 0 : existing.size
  const remaining = Math.max(0, size - offset)

  if (navigator.storage.estimate) {
    try {
      const { quota, usage } = await navigator.storage.estimate()
      if (quota !== undefined && usage !== undefined && quota - usage < remaining + QUOTA_HEADROOM) {
        throw 'save'
      }
    } catch (e) {
      if (e === 'save') throw e
    }
  }

  let writable: FileSystemWritableFileStream | undefined = await partHandle.createWritable({
    keepExistingData: offset > 0,
  })
  if (offset > 0) {
    await writable.seek(offset)
  }

  let closed = false

  async function closeWriter() {
    if (closed || !writable) return
    closed = true
    const w = writable
    writable = undefined
    await w.close()
  }

  return {
    offset,
    async write(chunk: Uint8Array) {
      if (!writable) throw 'save'
      try {
        await writable.write(new Uint8Array(chunk))
      } catch {
        throw 'save'
      }
    },
    closeWriter,
    async read(pos: number, length: number) {
      await closeWriter()
      const file = await partHandle.getFile()
      const slice = file.slice(pos, pos + length)
      return new Uint8Array(await slice.arrayBuffer())
    },
    async commit() {
      await closeWriter()
      let targetDir = partDir
      let targetName = partName
      let targetHandle: FileSystemFileHandle = partHandle

      if (typeof partHandle.move === 'function') {
        const doneDir = await root.getDirectoryHandle(DONE_DIR, { create: true })
        const doneName = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}.bin`
        await partHandle.move(doneDir, doneName)
        targetDir = doneDir
        targetName = doneName
        targetHandle = await doneDir.getFileHandle(doneName)
      }

      const file = await targetHandle.getFile()
      const url = URL.createObjectURL(file)
      onComplete({
        url,
        opfs: true,
        async cleanup() {
          URL.revokeObjectURL(url)
          try {
            await targetDir.removeEntry(targetName)
          } catch {
            // Already removed
          }
        },
      })
    },
    async discard() {
      await closeWriter().catch(() => {})
      try {
        await partDir.removeEntry(partName)
      } catch {
        // Already removed
      }
    },
    async pause() {
      await closeWriter().catch(() => {})
    },
  }
}

function openMemorySink(
  size: number,
  onComplete: (result: CompletedReceive) => void,
): ReceiveSink {
  if (size > MEMORY_FALLBACK_LIMIT) {
    throw 'limit'
  }
  const chunks: Uint8Array<ArrayBuffer>[] = []
  let assembled: Blob | undefined

  function getBlob(): Blob {
    if (!assembled) {
      assembled = new Blob(chunks)
    }
    return assembled
  }

  return {
    offset: 0,
    async write(chunk: Uint8Array) {
      chunks.push(new Uint8Array(chunk))
    },
    async closeWriter() {
      assembled = new Blob(chunks)
    },
    async read(pos: number, length: number) {
      const slice = getBlob().slice(pos, pos + length)
      return new Uint8Array(await slice.arrayBuffer())
    },
    async commit() {
      const url = URL.createObjectURL(getBlob())
      chunks.length = 0
      onComplete({
        url,
        opfs: false,
        async cleanup() {
          URL.revokeObjectURL(url)
        },
      })
    },
    async discard() {
      chunks.length = 0
      assembled = undefined
    },
    async pause() {
      chunks.length = 0
      assembled = undefined
    },
  }
}

export async function openReceiveSink(
  key: string,
  size: number,
  onComplete: (result: CompletedReceive) => void,
): Promise<ReceiveSink> {
  if (supportsOpfs()) {
    return openOpfsSink(key, size, onComplete)
  }
  return openMemorySink(size, onComplete)
}
