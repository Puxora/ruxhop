import { ref } from 'vue'
import type { BatchInfo } from '../account'
import type { Job } from '../desktop'

interface SavedItem {
  peerId: string
  fileName: string
  size: number
  batch?: BatchInfo
  jobId?: string
  downloadUrl?: string
}

export interface IncomingBatchResult {
  fileName: string
  totalBytes: number
  outcomeCount: number
  expectedCount: number
  outcomeKind?: 'image' | 'file'
  jobId?: string
  downloadUrl?: string
}

interface IncomingBatchState extends BatchInfo {
  peerId: string
  doneBytes: number
  lastFileName: string
  waitingNext: boolean
}

interface Pending {
  saved: Map<number, SavedItem>
  settled: Set<number>
}

// The active stage is only a view. A retry, switching peers, or a long pause
// between two offers must not reset the count of already saved files.
export function useIncomingBatch(graceMs = 4500) {
  const state = ref<IncomingBatchState>()
  const batches = new Map<string, Pending>()
  let timer = 0

  function clear() {
    if (timer) window.clearTimeout(timer)
    timer = 0
    state.value = undefined
  }

  function reset() {
    clear()
    batches.clear()
  }

  function ledger(peerId: string, info: BatchInfo) {
    const key = JSON.stringify([peerId, info.id])
    const group = batches.get(key) ?? { saved: new Map<number, SavedItem>(), settled: new Set<number>() }
    batches.delete(key)
    batches.set(key, group)
    if (batches.size > 32) batches.delete(batches.keys().next().value!)
    return group
  }

  function start(peerId: string, fileName: string, batch?: BatchInfo) {
    clear()
    if (!batch || batch.count <= 1) return
    state.value = {
      ...batch, peerId, doneBytes: batch.offsetBytes,
      lastFileName: fileName, waitingNext: false,
    }
  }

  function finishItem(
    item: SavedItem,
    onTimeoutFinalize: (result: IncomingBatchResult) => void,
    succeeded = true,
  ): IncomingBatchResult | null {
    const info = item.batch
    clear()
    if (!info || info.count <= 1) return null

    const group = ledger(item.peerId, info)
    if (succeeded) group.saved.set(info.index, item)
    group.settled.add(info.index)
    if (!group.saved.size) return null

    const summary = (): IncomingBatchResult => {
      const saved = [...group.saved.values()]
      const last = saved[saved.length - 1]
      return {
        fileName: last.fileName,
        jobId: last.jobId,
        downloadUrl: last.downloadUrl,
        totalBytes: saved.reduce((n, entry) => n + entry.size, 0),
        outcomeCount: saved.length,
        expectedCount: info.count,
        outcomeKind: info.kind,
      }
    }

    if (group.settled.size === info.count) return summary()
    state.value = {
      ...info,
      peerId: item.peerId,
      doneBytes: Math.min(info.totalBytes, Math.max(summary().totalBytes, info.offsetBytes + (succeeded ? item.size : 0))),
      lastFileName: item.fileName,
      waitingNext: true,
    }
    timer = window.setTimeout(() => {
      if (state.value?.peerId !== item.peerId || state.value.id !== info.id) return
      clear()
      onTimeoutFinalize(summary())
    }, graceMs)
    return null
  }

  return { state, start, finishItem, clear, reset }
}

// Tauri can deliver the same job through an event and a view snapshot. Consume
// all unseen completions oldest first, including jobs never observed in flight.
export function incomingReceipts(onReceipt: (job: Job) => void) {
  const seen = new Set<string>()
  let initialized = false
  function accept(job: Job, notify = true) {
    if (!job.incoming || seen.has(job.id)) return
    seen.add(job.id)
    if (seen.size > 1024) seen.delete(seen.values().next().value!)
    if (notify) onReceipt(job)
  }
  return {
    accept,
    completed: (id: string) => seen.has(id),
    sync(recent: Job[]) {
      for (let i = recent.length - 1; i >= 0; i--) accept(recent[i], initialized)
      initialized = true
    },
  }
}
