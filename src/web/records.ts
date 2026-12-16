import { computed, ref } from 'vue'
import { canOfferBatchSave, saveFiles, type SavedFile } from './saveFiles'
import { groupByDate } from '../utils/format'

export interface SessionRecord {
  id: string
  name: string
  peerName?: string
  size: number
  status: string
  incoming: boolean
  time: number
  url?: string
  blob?: Blob
  group?: string
  index?: number
  cleanup?: () => Promise<void>
}

function disposeRecord(record?: SessionRecord) {
  if (record?.cleanup) void record.cleanup()
  else if (record?.url) URL.revokeObjectURL(record.url)
}

export function useWebRecords(limit = 100) {
  const records = ref<SessionRecord[]>([])
  let recordSeq = 0

  const receivedDownloads = computed(() => records.value.filter((r) => Boolean(r.url)))
  const groupedRecords = computed(() => groupByDate(records.value))

  function downloads(url: string | undefined, allImages: boolean) {
    const current = receivedDownloads.value.find(entry => entry.url === url)
    if (!url || !current) return []
    const items = allImages && current.group
      ? receivedDownloads.value.filter(entry => entry.group === current.group)
      : [current]
    const distinct = new Map<number, SavedFile>()
    for (const { name, blob, url, index } of items) {
      if (blob && url && !distinct.has(index ?? 1)) distinct.set(index ?? 1, { name, blob, url })
    }
    return [...distinct.values()].reverse()
  }

  function canSaveTogether(url: string | undefined, count = 0) {
    return count > 1 && canOfferBatchSave() && downloads(url, true).length === count
  }

  function saveRecord(url?: string, allImages = false) {
    return saveFiles(downloads(url, allImages))
  }

  function push(entry: Omit<SessionRecord, 'id' | 'time'>) {
    records.value.unshift({
      ...entry,
      id: `${Date.now()}-${++recordSeq}`,
      time: Math.floor(Date.now() / 1000),
    })
    if (records.value.length > limit) {
      disposeRecord(records.value.pop())
    }
  }

  function remove(id: string) {
    const idx = records.value.findIndex((r) => r.id === id)
    if (idx === -1) return
    const [removed] = records.value.splice(idx, 1)
    disposeRecord(removed)
  }

  function clear() {
    for (const r of records.value) disposeRecord(r)
    records.value = []
  }

  return {
    records,
    receivedDownloads,
    groupedRecords,
    saveRecord,
    canSaveTogether,
    push,
    remove,
    clear,
  }
}
