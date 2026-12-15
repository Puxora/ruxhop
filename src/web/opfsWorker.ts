/// <reference lib="webworker" />

interface WorkerRequest {
  id: number
  op: 'open' | 'write' | 'close' | 'discard'
  partDir?: string
  partName?: string
  size?: number
  chunk?: Uint8Array
}

let access: FileSystemSyncAccessHandle | undefined
let writePos = 0
let currentDir: FileSystemDirectoryHandle | undefined
let currentName = ''

function closeHandle() {
  if (!access) return
  try {
    access.flush()
  } catch {
    // Ignore flush errors on close
  }
  try {
    access.close()
  } catch {
    // Ignore close errors
  }
  access = undefined
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const msg = event.data
  try {
    if (msg.op === 'open') {
      closeHandle()
      const root = await navigator.storage.getDirectory()
      const dir = await root.getDirectoryHandle(msg.partDir || 'relayleaf-part', { create: true })
      const handle = await dir.getFileHandle(msg.partName || 'file.part', { create: true })
      if (typeof handle.createSyncAccessHandle !== 'function') {
        throw new Error('unsupported')
      }
      access = await handle.createSyncAccessHandle()
      currentDir = dir
      currentName = msg.partName || 'file.part'
      const existing = access.getSize()
      const total = msg.size ?? 0
      if (existing > total) {
        access.truncate(0)
        writePos = 0
      } else {
        writePos = existing
      }
      self.postMessage({ id: msg.id, ok: true, offset: writePos })
      return
    }

    if (msg.op === 'write') {
      if (!access || !msg.chunk) throw new Error('closed')
      const written = access.write(msg.chunk, { at: writePos })
      writePos += written
      self.postMessage({ id: msg.id, ok: true })
      return
    }

    if (msg.op === 'close') {
      closeHandle()
      self.postMessage({ id: msg.id, ok: true })
      return
    }

    if (msg.op === 'discard') {
      closeHandle()
      if (currentDir && currentName) {
        try {
          await currentDir.removeEntry(currentName)
        } catch {
          // Ignore missing file
        }
      }
      self.postMessage({ id: msg.id, ok: true })
      return
    }
  } catch (err) {
    closeHandle()
    self.postMessage({
      id: msg.id,
      ok: false,
      error: err instanceof Error ? err.message : 'save',
    })
  }
}
