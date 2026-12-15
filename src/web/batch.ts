import { ref } from 'vue'
import type { Batch, BatchInfo } from '../account'
import type { Guest } from '../wasm/ruxhop_web'

export const WEB_LIMIT = 128 * 1024 * 1024 * 1024
const IDLE_TIMEOUT_MS = 120_000
const IMAGE_EXT_RE = /\.(jpe?g|png|gif|webp|bmp|heic|heif|avif|svg)$/i

function isImageFile(file: File): boolean {
  return file.type.startsWith('image/') || IMAGE_EXT_RE.test(file.name)
}

function nextBatchId(): string {
  return `b${Date.now().toString(16)}${Math.random().toString(16).slice(2, 6)}`
}

type BatchAwareGuest = Guest & {
  send_file: (name: string, size: number, reader: unknown, batchJson?: string) => Promise<void>
  send_file_to: (
    peer: string,
    name: string,
    size: number,
    reader: unknown,
    batchJson?: string,
  ) => Promise<void>
}

export interface BatchRecord {
  name: string
  size: number
  status: 'done' | 'failed' | 'cancelled' | 'denied'
}

export function useBatch(onRecord?: (record: BatchRecord) => void) {
  const batch = ref<Batch>()
  const progress = ref(0)
  const total = ref(0)
  const phase = ref<'hashing' | 'connecting' | 'waiting' | 'sending' | 'verifying'>('sending')

  let files: (File | undefined)[] = []
  let stopped = false
  let running: Guest | undefined
  let idleTimer = 0

  function clearIdleTimer() {
    if (idleTimer) {
      clearTimeout(idleTimer)
      idleTimer = 0
    }
  }

  function touchProgress(done: number, nextPhase?: string, nextTotal?: number) {
    progress.value = done
    if (typeof nextTotal === 'number') total.value = nextTotal
    if (
      nextPhase === 'hashing' ||
      nextPhase === 'connecting' ||
      nextPhase === 'waiting' ||
      nextPhase === 'sending' ||
      nextPhase === 'verifying'
    ) {
      phase.value = nextPhase
    }
    if (running) {
      clearIdleTimer()
      // Waiting for recipient approval uses a longer window; active streaming uses idle timeout.
      const waitMs = phase.value === 'waiting' ? 130_000 : IDLE_TIMEOUT_MS
      idleTimer = window.setTimeout(() => running?.cancel(), waitMs)
    }
  }

  function stop() {
    stopped = true
    clearIdleTimer()
    running?.cancel()
    batch.value?.items.forEach((i) => {
      if (i.status === 'queued') i.status = 'cancelled'
    })
  }

  function clear() {
    stop()
    files = []
    batch.value = undefined
  }

  async function send(endpoint: Guest, peer: string, picked?: File[]) {
    if (running) throw 'busy'
    if (picked) {
      if (picked.length > 500) throw 'limit'
      files = picked
      const allImages = picked.length > 0 && picked.every(isImageFile)
      const totalBytes = picked.reduce((sum, f) => sum + (f?.size || 0), 0)
      batch.value = {
        id: nextBatchId(),
        peer,
        kind: allImages ? 'image' : undefined,
        totalBytes,
        doneBytes: 0,
        running: false,
        items: files.map((file) => ({ name: file!.name, size: file!.size, status: 'queued' })),
      }
    }
    const current = batch.value
    if (!current || current.peer !== peer) return
    current.id = current.id || nextBatchId()
    let totalBytes = 0
    let completedBytes = 0
    for (const [idx, item] of current.items.entries()) {
      const size = files[idx]?.size ?? item.size ?? 0
      item.size = size
      totalBytes += size
      if (item.status === 'done' || item.status === 'denied') {
        completedBytes += size
      } else {
        item.status = 'queued'
        item.error = undefined
      }
    }
    current.totalBytes = totalBytes
    current.doneBytes = completedBytes
    current.running = true
    running = endpoint
    stopped = false
    const sender = endpoint as BatchAwareGuest
    try {
      const totalCount = current.items.length
      for (const [index, item] of current.items.entries()) {
        if (stopped || batch.value !== current) break
        const file = files[index]
        if (item.status !== 'queued' || !file) continue
        item.status = 'sending'
        phase.value = 'hashing'
        progress.value = 0
        total.value = file.size
        const batchMeta: BatchInfo | undefined =
          totalCount > 1
            ? {
                id: current.id!,
                index: index + 1,
                count: totalCount,
                totalBytes: current.totalBytes || file.size,
                offsetBytes: Math.min(current.doneBytes || 0, current.totalBytes || file.size),
                kind: current.kind,
              }
            : undefined
        const batchJson = batchMeta ? JSON.stringify(batchMeta) : undefined
        try {
          if (file.size > WEB_LIMIT) throw 'limit'
          const reader = async (offset: number, length: number) =>
            new Uint8Array(await file.slice(offset, offset + length).arrayBuffer())
          touchProgress(0, 'hashing', file.size)
          if (peer) await sender.send_file_to(peer, file.name, file.size, reader, batchJson)
          else await sender.send_file(file.name, file.size, reader, batchJson)
          item.status = 'done'
          current.doneBytes = (current.doneBytes || 0) + file.size
          files[index] = undefined
          onRecord?.({ name: file.name, size: file.size, status: 'done' })
        } catch (e) {
          if (stopped || e === 'cancelled') {
            item.status = 'cancelled'
            onRecord?.({ name: file.name, size: file.size, status: 'cancelled' })
          } else if (e === 'denied') {
            item.status = 'denied'
            current.doneBytes = (current.doneBytes || 0) + file.size
            files[index] = undefined
            onRecord?.({ name: file.name, size: file.size, status: 'denied' })
          } else {
            item.status = 'failed'
            current.doneBytes = (current.doneBytes || 0) + file.size
            item.error =
              typeof e === 'string' && ['limit', 'filename', 'offline', 'file', 'save'].includes(e)
                ? e
                : 'failed'
            onRecord?.({ name: file.name, size: file.size, status: 'failed' })
          }
        } finally {
          clearIdleTimer()
        }
      }
    } finally {
      clearIdleTimer()
      current.running = false
      running = undefined
    }
  }

  return { batch, send, stop, clear, progress, total, phase, touchProgress }
}
