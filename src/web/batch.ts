import { ref } from 'vue'
import type { Batch } from '../account'
import type { Guest } from '../wasm/relayleaf_web'

export const WEB_LIMIT = 128 * 1024 * 1024 * 1024
const IDLE_TIMEOUT_MS = 120_000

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
      batch.value = {
        peer,
        running: false,
        items: files.map((file) => ({ name: file!.name, status: 'queued' })),
      }
    }
    const current = batch.value
    if (!current || current.peer !== peer) return
    current.running = true
    running = endpoint
    stopped = false
    for (const item of current.items) {
      if (item.status !== 'done' && item.status !== 'denied') {
        item.status = 'queued'
        item.error = undefined
      }
    }
    try {
      for (const [index, item] of current.items.entries()) {
        if (stopped || batch.value !== current) break
        const file = files[index]
        if (item.status !== 'queued' || !file) continue
        item.status = 'sending'
        phase.value = 'hashing'
        progress.value = 0
        total.value = file.size
        try {
          if (file.size > WEB_LIMIT) throw 'limit'
          const reader = async (offset: number, length: number) =>
            new Uint8Array(await file.slice(offset, offset + length).arrayBuffer())
          touchProgress(0, 'hashing', file.size)
          if (peer) await endpoint.send_file_to(peer, file.name, file.size, reader)
          else await endpoint.send_file(file.name, file.size, reader)
          item.status = 'done'
          files[index] = undefined
          onRecord?.({ name: file.name, size: file.size, status: 'done' })
        } catch (e) {
          if (stopped) {
            item.status = 'cancelled'
            onRecord?.({ name: file.name, size: file.size, status: 'cancelled' })
          } else if (e === 'denied') {
            item.status = 'denied'
            files[index] = undefined
            onRecord?.({ name: file.name, size: file.size, status: 'denied' })
          } else {
            item.status = 'failed'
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
