import { ref } from 'vue'
import type { BatchInfo } from '../account'

export interface IncomingBatchState {
  id: string
  peerId: string
  count: number
  index: number
  totalBytes: number
  doneBytes: number
  kind?: 'image' | 'file'
  completedCount: number
  lastFileName: string
  lastJobId?: string
  lastDownloadUrl?: string
  waitingNext: boolean
}

export interface IncomingBatchResult {
  fileName: string
  totalBytes: number
  outcomeCount: number
  outcomeKind?: 'image' | 'file'
  jobId?: string
  downloadUrl?: string
}

export function useIncomingBatch(graceMs = 4500) {
  const state = ref<IncomingBatchState>()
  let timer = 0

  function clearTimer() {
    if (timer) {
      window.clearTimeout(timer)
      timer = 0
    }
  }

  function clear() {
    clearTimer()
    state.value = undefined
  }

  function start(peerId: string, fileName: string, batch?: BatchInfo) {
    if (!batch || batch.count <= 1) {
      clear()
      return
    }
    clearTimer()
    const prev = state.value
    if (prev && prev.id === batch.id) {
      state.value = {
        ...prev,
        index: batch.index,
        totalBytes: Math.max(prev.totalBytes, batch.totalBytes),
        doneBytes: Math.max(prev.doneBytes, batch.offsetBytes),
        lastFileName: fileName,
        waitingNext: false,
      }
      return
    }
    state.value = {
      id: batch.id,
      peerId,
      count: batch.count,
      index: batch.index,
      totalBytes: batch.totalBytes,
      doneBytes: batch.offsetBytes,
      kind: batch.kind,
      completedCount: 0,
      lastFileName: fileName,
      waitingNext: false,
    }
  }

  function finishItem(
    params: {
      peerId: string
      fileName: string
      size: number
      batch?: BatchInfo
      jobId?: string
      downloadUrl?: string
    },
    onTimeoutFinalize: (result: IncomingBatchResult) => void,
  ): IncomingBatchResult | null {
    const info = params.batch
    if (!info || info.count <= 1) {
      clear()
      return null
    }
    const prev = state.value
    const completedCount = (prev && prev.id === info.id ? prev.completedCount : 0) + 1
    const totalBytes = Math.max(
      prev && prev.id === info.id ? prev.totalBytes : 0,
      info.totalBytes,
      info.offsetBytes + params.size,
    )
    const doneBytes = Math.min(totalBytes, info.offsetBytes + params.size)
    if (info.index < info.count) {
      state.value = {
        id: info.id,
        peerId: params.peerId,
        count: info.count,
        index: info.index,
        totalBytes,
        doneBytes,
        kind: info.kind,
        completedCount,
        lastFileName: params.fileName,
        lastJobId: params.jobId,
        lastDownloadUrl: params.downloadUrl,
        waitingNext: true,
      }
      clearTimer()
      timer = window.setTimeout(() => {
        const cur = state.value
        if (!cur || !cur.waitingNext) return
        clear()
        onTimeoutFinalize({
          fileName: cur.lastFileName,
          totalBytes: cur.doneBytes,
          outcomeCount: cur.completedCount,
          outcomeKind: cur.kind,
          jobId: cur.lastJobId,
          downloadUrl: cur.lastDownloadUrl,
        })
      }, graceMs)
      return null
    }
    clear()
    return {
      fileName: params.fileName,
      totalBytes,
      outcomeCount: completedCount,
      outcomeKind: info.kind,
      jobId: params.jobId,
      downloadUrl: params.downloadUrl,
    }
  }

  return {
    state,
    start,
    finishItem,
    clear,
  }
}
