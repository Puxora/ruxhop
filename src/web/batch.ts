import { ref } from 'vue'
import type { Batch } from '../account'
import type { Guest } from '../wasm/relayleaf_web'

export const WEB_LIMIT = 96 * 1024 * 1024
export function useBatch() {
  const batch = ref<Batch>()
  const progress = ref(0),
    total = ref(0)
  let files: (File | undefined)[] = [],
    stopped = false,
    running: Guest | undefined
  function stop() {
    stopped = true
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
        progress.value = 0
        total.value = file.size
        let timeout = 0
        try {
          if (file.size > WEB_LIMIT) throw 'limit'
          const bytes = new Uint8Array(await file.arrayBuffer())
          if (stopped) throw 'cancelled'
          timeout = window.setTimeout(() => endpoint.cancel(), 300000)
          if (peer) await endpoint.send_to(peer, file.name, bytes)
          else await endpoint.send(file.name, bytes)
          item.status = 'done'
          files[index] = undefined
        } catch (e) {
          if (stopped) item.status = 'cancelled'
          else if (e === 'denied') {
            item.status = 'denied'
            files[index] = undefined
          } else {
            item.status = 'failed'
            item.error =
              typeof e === 'string' && ['limit', 'filename', 'offline'].includes(e) ? e : 'failed'
          }
        } finally {
          clearTimeout(timeout)
        }
      }
    } finally {
      current.running = false
      running = undefined
    }
  }
  return { batch, send, stop, clear, progress, total }
}
