import { computed, reactive, shallowReactive } from 'vue'
import type { Batch, BatchInfo, BatchItem } from '../account'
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

export interface BatchRecord {
  peer: string
  name: string
  size: number
  status: 'done' | 'failed' | 'cancelled' | 'denied'
}

interface Lane {
  batch: Batch
  files: (File | undefined)[]
  endpoint: Guest
}
interface Upload {
  lane: Lane
  item: BatchItem
  timer?: number
}

export function useBatch(selected: () => string, onRecord?: (record: BatchRecord) => void) {
  const lanes = shallowReactive(new Map<string, Lane>())
  const tasks = new Map<string, Upload>()
  const batches = computed(() => Array.from(lanes.values(), lane => lane.batch))
  const batch = computed(() => lanes.get(selected())?.batch)
  const busy = computed(() => batches.value.some(b => b.running))
  const current = computed(() => batch.value?.items.find(i => i.status === 'sending'))
  const progress = computed(() => current.value?.progress || 0)
  const total = computed(() => current.value?.size || 0)
  const phase = computed(() => current.value?.phase)

  // Each slot owns one file stream. Hand it directly to the oldest waiting worker.
  const waiters: Array<() => void> = []
  let available = 6
  async function acquire() {
    if (available) available--
    else await new Promise<void>(resolve => waiters.push(resolve))
  }
  function release() {
    const next = waiters.shift()
    if (next) next()
    else available++
  }

  function touchProgress(key: string, done: number, nextPhase: string) {
    const task = tasks.get(key)
    if (!task || task.item.status !== 'sending') return
    task.item.progress = done
    task.item.phase = nextPhase
    clearTimeout(task.timer)
    const timeout = nextPhase === 'waiting' ? 130_000 : IDLE_TIMEOUT_MS
    task.timer = window.setTimeout(() => task.lane.endpoint.cancel_file(key), timeout)
  }

  function cancelItem(id: string, index: number) {
    const lane = Array.from(lanes.values()).find(lane => lane.batch.id === id)
    const item = lane?.batch.items[index]
    if (!lane || !item || !['sending', 'queued'].includes(item.status)) return
    const key = id + ':' + (index + 1)
    if (item.status === 'sending') lane.endpoint.cancel_file(key)
    item.status = 'cancelled'
  }

  function stop(id = batch.value?.id) {
    const group = batches.value.find(b => b.id === id)
    if (group?.running && id) group.items.forEach((_, index) => cancelItem(id, index))
  }
  function clear() {
    if (!batch.value?.running) lanes.delete(selected())
  }
  function clearFinished() {
    for (const group of batches.value) {
      if (!group.running) lanes.delete(group.peer)
    }
  }
  function resetBatches() {
    for (const group of batches.value) stop(group.id)
    lanes.clear()
  }

  async function upload(lane: Lane, index: number) {
    const { batch: group, files, endpoint } = lane
    const item = group.items[index]!
    const file = files[index]!
    const key = group.id + ':' + (index + 1)
    const info: BatchInfo = {
      id: group.id!, index: index + 1, count: group.items.length,
      totalBytes: group.totalBytes!, offsetBytes: group.doneBytes!, kind: group.kind,
    }
    const task: Upload = { lane, item }
    tasks.set(key, task)
    item.status = 'sending'
    touchProgress(key, 0, 'hashing')
    try {
      if (file.size > WEB_LIMIT) throw 'limit'
      const reader = async (offset: number, length: number) =>
        new Uint8Array(await file.slice(offset, offset + length).arrayBuffer())
      const meta = JSON.stringify(info)
      if (group.peer) await endpoint.send_file_to(group.peer, file.name, file.size, reader, meta)
      else await endpoint.send_file(file.name, file.size, reader, meta)
      item.status = 'done'
      group.doneBytes = (group.doneBytes || 0) + file.size
      files[index] = undefined
    } catch (e) {
      if (e === 'cancelled') item.status = 'cancelled'
      else if (e === 'denied') {
        item.status = 'denied'
        files[index] = undefined
      } else {
        item.status = 'failed'
        item.error = typeof e === 'string' && ['limit', 'filename', 'offline', 'file', 'save'].includes(e)
          ? e : 'failed'
      }
    } finally {
      clearTimeout(task.timer)
      tasks.delete(key)
    }
    if (lanes.get(group.peer) === lane) {
      onRecord?.({ peer: group.peer, name: file.name, size: file.size, status: item.status })
    }
  }

  async function worker(lane: Lane) {
    const group = lane.batch
    while (group.items.some(item => item.status === 'queued')) {
      await acquire()
      try {
        // Older receivers key partial files by name. Never write two namesakes together.
        const index = group.items.findIndex(item => item.status === 'queued' &&
          !group.items.some(other => other.status === 'sending' && other.name === item.name))
        if (index < 0) return
        await upload(lane, index)
      } finally {
        release()
      }
    }
  }

  async function send(endpoint: Guest, peer: string, picked?: File[], width = 2) {
    if (lanes.get(peer)?.batch.running) throw 'busy'
    if (picked) {
      if (!picked.length || picked.length > 500) throw 'limit'
      const group = reactive<Batch>({
        id: nextBatchId(), peer, running: false,
        kind: picked.every(isImageFile) ? 'image' : undefined,
        totalBytes: picked.reduce((sum, file) => sum + file.size, 0),
        doneBytes: 0,
        items: picked.map(file => ({ name: file.name, size: file.size, status: 'queued' })),
      })
      lanes.set(peer, { batch: group, files: [...picked], endpoint })
    }
    const lane = lanes.get(peer)
    if (!lane) return
    lane.endpoint = endpoint
    const group = lane.batch
    for (const item of group.items) {
      if (item.status === 'done' || item.status === 'denied') continue
      item.status = 'queued'
      item.error = item.phase = item.progress = undefined
    }
    group.running = true
    try {
      await Promise.all(Array.from({ length: Math.min(width, group.items.length) }, () => worker(lane)))
    } finally {
      group.running = false
    }
  }

  return { batch, batches, busy, send, stop, clear, clearFinished, cancelItem, resetBatches, progress, total, phase, touchProgress }
}
