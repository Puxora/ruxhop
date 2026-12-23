import { ref, computed, onMounted, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { notificationLabels } from './utils/notificationLabels'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { Batch, BatchInfo, Center } from './account'

export interface Device {
  guest?: boolean
  id: string
  name: string
  kind: string
  auto: boolean
  route: string | null
  online: boolean
  centerOnline?: boolean
  probing?: boolean
  link?: import('./utils/links').LinkInfo | null
  last?: number
}

export interface Job {
  id: string
  name: string
  size: number
  done: number
  prepared?: number
  status: string
  incoming: boolean
  time: number
  peer: string
  peerName?: string
  path?: string
  batch?: BatchInfo
}

export interface PendingRequest {
  id: string
  type: string
  code?: string
  name: string
  kind?: string
  file?: string
  size?: number
  batch?: BatchInfo
  until: number
}

export interface ClipboardRecord {
  id: string
  peer: string
  peerName: string
  incoming: boolean
  kind: 'text/plain' | 'image/png'
  text?: string
  size: number
  hash: string
  time: number
  width?: number
  height?: number
  hasImage?: boolean
  loaded?: boolean
}

export interface View {
  center?: Center
  batch?: Batch
  batches?: Batch[]
  id: string
  hostname?: string
  me?: string
  owner?: string
  revoked: boolean
  internet: boolean
  autoAll?: boolean
  autostart?: boolean
  contextMenu?: boolean
  canContextMenu?: boolean
  wakeShortcut?: string
  wakeShortcutActive?: boolean
  version?: string
  autoUpdate?: boolean
  repoUrl?: string
  clipboardSync?: boolean
  clipboard?: ClipboardRecord[]
  clipboardSeq?: number
  devices: Device[]
  inbox: string
  invite?: { ticket: string; code: string; until: number; url?: string; guest?: boolean }
  requests: PendingRequest[]
  jobs: Job[]
  recent: Job[]
  joining?: string
  error?: string
}

export interface DropInfo {
  names: string[]
  size: number
  approx?: boolean
}

export interface UpdateInfo {
  current: string
  latest: string
  available: boolean
  url: string
  downloadUrl?: string
  installMode?: 'nsis' | 'portable' | 'manual'
  canSelfUpdate?: boolean
  notes?: string
  publishedAt?: string
}

export interface UpdateInstallProgress {
  stage: 'idle' | 'downloading' | 'verifying' | 'ready' | 'installing' | 'error'
  downloaded: number
  total?: number
  percent?: number
  error?: string
}

export type UpdateState = 'idle' | 'checking' | 'latest' | 'available' | 'error'

export function useDesktop(receive: (job: Job) => void) {
  const { t, locale, te } = useI18n()
  const view = ref<View>()
  const message = ref('')
  const clock = ref(Date.now() / 1000)
  const dropped = ref<string[]>([])
  const droppedSize = ref(0)
  const droppedApprox = ref(false)
  const dropSource = ref<'drop' | 'context'>('drop')
  const dragging = ref(false)
  const updateState = ref<UpdateState>('idle')
  const updateInfo = ref<UpdateInfo>()
  const updateProgress = ref<UpdateInstallProgress>({ stage: 'idle', downloaded: 0 })
  const updateNotice = ref<string>('')
  let stagedUpdateVersion: string | undefined
  let coldStartUpdatePrompted = false
  let updateNoticeTimer = 0
  let offUpdateProgress: UnlistenFn | undefined
  const clipboardImages = ref<Record<string, string>>({})
  const loadingClipboardIds = ref<Record<string, boolean>>({})
  const attemptedClipboardIds = new Set<string>()
  const pending = computed(() => view.value?.requests[0])
  const host = computed(
    () => !!view.value && (!!view.value.center || view.value.id === view.value.owner),
  )
  const pendingPeers = ref(new Set<string>())
  const isSending = (id: string) => pendingPeers.value.has(id) ||
    Boolean(view.value?.batches?.some(b => b.peer === id && b.running))
  const sending = computed(() => pendingPeers.value.size > 0 || !!view.value?.batches?.some(b => b.running))

  let timer = 0
  let notice = 0
  let updateTimer = 0
  let offIncoming: UnlistenFn | undefined
  let refreshTimer = 0
  let offReady: UnlistenFn | undefined
  let offHover: UnlistenFn | undefined
  let stamp = 0
  let rendered = 0

  const call = (op: string, args: Record<string, unknown> = {}) =>
    invoke<View>('device', { args: { op, ...args } })

  function notify(s: string) {
    message.value = s
    clearTimeout(notice)
    notice = window.setTimeout(() => (message.value = ''), 3600)
  }

  async function updateView(op: string, args: Record<string, unknown> = {}) {
    const n = ++stamp
    const data = await call(op, args)
    // The committed logout snapshot supersedes every poll started while
    // waiting for confirmation, including one that finished out of order.
    if (op === 'center' || n >= rendered) {
      rendered = op === 'center' ? ++stamp : n
      view.value = data
    }
  }

  async function act(op: string, args: Record<string, unknown> = {}) {
    try {
      await updateView(op, args)
      return true
    } catch (e) {
      notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
      return false
    }
  }

  watch(
    () => view.value?.error,
    (code) => {
      if (code) {
        notify(t(te('error.' + code) ? 'error.' + code : 'error.failed'))
        void act('dismiss')
      }
    },
  )

  async function send(op: string, id: string) {
    if (isSending(id)) { notify(t('error.busy')); return }
    pendingPeers.value.add(id)
    if (op === 'drop') {
      dropped.value = []
      droppedSize.value = 0
      droppedApprox.value = false
    }
    try {
      await act(op, { id })
    } finally {
      pendingPeers.value.delete(id)
      void act('view')
    }
  }

  async function discard() {
    dropped.value = []
    droppedSize.value = 0
    droppedApprox.value = false
    await act('discard')
  }

  async function openExternal(url: string) {
    try {
      await invoke('device', { args: { op: 'openUrl', url } })
    } catch (e) {
      notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
    }
  }

  async function fetchClipboardImage(id: string, notifyOnError = false) {
    if (clipboardImages.value[id] || loadingClipboardIds.value[id]) return
    loadingClipboardIds.value = { ...loadingClipboardIds.value, [id]: true }
    try {
      const res = await invoke<{ dataUrl?: string }>('device', {
        args: { op: 'clipboardImage', id },
      })
      if (res?.dataUrl) {
        clipboardImages.value = { ...clipboardImages.value, [id]: res.dataUrl }
      }
    } catch (e) {
      if (notifyOnError) {
        notify(t(te('error.' + e) ? 'error.' + e : 'error.offline'))
      }
    } finally {
      const next = { ...loadingClipboardIds.value }
      delete next[id]
      loadingClipboardIds.value = next
    }
  }

  watch(
    () => view.value?.clipboardSeq,
    () => {
      const items = view.value?.clipboard ?? []
      const liveIds = new Set(items.map((i) => i.id))
      const nextCache: Record<string, string> = {}
      let pruned = false
      for (const [k, url] of Object.entries(clipboardImages.value)) {
        if (liveIds.has(k)) nextCache[k] = url
        else pruned = true
      }
      if (pruned) clipboardImages.value = nextCache
      for (const id of Array.from(attemptedClipboardIds)) {
        if (!liveIds.has(id)) attemptedClipboardIds.delete(id)
      }
      for (const item of items) {
        if (
          item.hasImage &&
          !clipboardImages.value[item.id] &&
          (item.loaded !== false || !attemptedClipboardIds.has(item.id))
        ) {
          attemptedClipboardIds.add(item.id)
          void fetchClipboardImage(item.id, false)
        }
      }
    },
    { immediate: true },
  )

  function dismissUpdateNotice() {
    clearTimeout(updateNoticeTimer)
    updateNotice.value = ''
  }

  function resetUpdateProgress() {
    if (updateProgress.value.stage === 'error') {
      updateProgress.value = { stage: 'idle', downloaded: 0 }
    }
  }

  async function checkUpdate(silent = false): Promise<UpdateInfo | undefined> {
    if (updateState.value === 'checking') return updateInfo.value
    updateState.value = 'checking'
    try {
      const info = await invoke<UpdateInfo>('device', { args: { op: 'checkUpdate' } })
      if (updateProgress.value.stage === 'ready' && stagedUpdateVersion !== info.latest) {
        updateProgress.value = { stage: 'idle', downloaded: 0 }
      }
      updateInfo.value = info
      updateState.value = info.available ? 'available' : 'latest'
      if (silent && info.available && !coldStartUpdatePrompted) {
        coldStartUpdatePrompted = true
        updateNotice.value = info.latest
        clearTimeout(updateNoticeTimer)
        updateNoticeTimer = window.setTimeout(() => {
          updateNotice.value = ''
        }, 6200)
      } else if (!silent && !info.available) {
        notify(t('upToDate'))
      }
      return info
    } catch (e) {
      updateState.value = silent ? 'idle' : 'error'
      if (!silent) {
        notify(t(te('error.' + e) ? 'error.' + e : 'error.updateCheckFailed'))
      }
      return undefined
    }
  }

  async function downloadUpdate(): Promise<boolean> {
    const info = updateInfo.value
    if (!info?.canSelfUpdate) {
      return false
    }
    if (
      updateProgress.value.stage === 'downloading' ||
      updateProgress.value.stage === 'verifying' ||
      updateProgress.value.stage === 'installing'
    ) {
      return false
    }
    if (updateProgress.value.stage === 'ready' && stagedUpdateVersion === info.latest) {
      return true
    }
    dismissUpdateNotice()
    updateProgress.value = { stage: 'downloading', downloaded: 0, percent: 0 }
    try {
      await invoke('device', {
        args: {
          op: 'downloadUpdate',
          version: info.latest,
        },
      })
      stagedUpdateVersion = info.latest
      updateProgress.value = {
        ...updateProgress.value,
        stage: 'ready',
        percent: 100,
      }
      return true
    } catch (e) {
      const code = typeof e === 'string' && te('error.' + e) ? e : 'updateDownloadFailed'
      if (code === 'updateCancelled') {
        updateProgress.value = { stage: 'idle', downloaded: 0 }
      } else {
        updateProgress.value = {
          stage: 'error',
          downloaded: updateProgress.value.downloaded,
          total: updateProgress.value.total,
          error: code,
        }
      }
      return false
    }
  }

  async function applyUpdate(): Promise<boolean> {
    if (updateProgress.value.stage !== 'ready' || stagedUpdateVersion !== updateInfo.value?.latest) {
      return false
    }
    if (view.value?.jobs.length || sending.value) {
      updateProgress.value = {
        ...updateProgress.value,
        stage: 'error',
        error: 'updateBusy',
      }
      return false
    }
    updateProgress.value = {
      ...updateProgress.value,
      stage: 'installing',
      percent: 100,
      error: undefined,
    }
    try {
      await invoke('device', { args: { op: 'applyUpdate', version: stagedUpdateVersion } })
      return true
    } catch (e) {
      const code = typeof e === 'string' && te('error.' + e) ? e : 'updateInstallFailed'
      updateProgress.value = {
        stage: 'error',
        downloaded: updateProgress.value.downloaded,
        total: updateProgress.value.total,
        error: code,
      }
      return false
    }
  }

  async function cancelUpdate() {
    try {
      await invoke('device', { args: { op: 'cancelUpdate' } })
    } catch {
      // Ignore cancel errors if download already finished.
    }
  }

  const labels = () =>
    act('labels', {
      show: t('tray.show'),
      settings: t('tray.settings'),
      quit: t('tray.quit'),
      contextMenuLabel: t('contextMenuLabel'),
      ...notificationLabels(t),
    })
  watch(locale, labels)

  async function pullDropInfo(source: 'drop' | 'context') {
    const info = await invoke<DropInfo>('device', { args: { op: 'dropInfo' } }).catch(() => ({
      names: [],
      size: 0,
      approx: false,
    }))
    if (info.names.length) {
      dropSource.value = source
      droppedSize.value = info.size || 0
      droppedApprox.value = Boolean(info.approx)
      dropped.value = info.names
    }
  }

  onMounted(async () => {
    offUpdateProgress = await listen<{
      stage?: 'downloading' | 'verifying' | 'installing'
      downloaded?: number
      total?: number
      percent?: number
    }>('update-progress', ({ payload }) => {
      if (!payload?.stage) return
      updateProgress.value = {
        stage: payload.stage,
        downloaded: payload.downloaded ?? 0,
        total: payload.total,
        percent: payload.percent,
      }
    }).catch(() => undefined)
    offIncoming = await listen<Job | null>('transfer-incoming', ({ payload }) => {
      if (payload) receive(payload)
      if (refreshTimer) return
      refreshTimer = window.setTimeout(() => {
        refreshTimer = 0
        void act('view')
      }, 30)
    }).catch(() => undefined)
    await act('view')
    void labels()
    void pullDropInfo('context')
    if (view.value?.autoUpdate !== false) {
      updateTimer = window.setTimeout(() => {
        void checkUpdate(true)
      }, 2400)
    }
    let polling = false
    const tick = () => {
      clock.value = Date.now() / 1000
      if (!polling) {
        polling = true
        void act('view').finally(() => { polling = false })
      }
      const busyNow = Boolean(view.value?.jobs.length || sending.value)
      timer = window.setTimeout(tick, busyNow ? 200 : view.value?.devices.some(d => d.probing && d.centerOnline) ? 300 : 600)
    }
    timer = window.setTimeout(tick, 400)
    offReady = await listen<string>('files-ready', async (event) => {
      dragging.value = false
      const source = event.payload === 'context' ? 'context' : 'drop'
      await pullDropInfo(source)
    })
    offHover = await listen<boolean>('files-hover', (event) => {
      dragging.value = Boolean(event.payload)
    })
  })

  onBeforeUnmount(() => {
    clearTimeout(timer)
    clearTimeout(notice)
    clearTimeout(updateTimer)
    clearTimeout(updateNoticeTimer)
    clearTimeout(refreshTimer)
    offUpdateProgress?.()
    offIncoming?.()
    offReady?.()
    offHover?.()
  })

  return {
    view,
    updateView,
    message,
    clock,
    pending,
    host,
    sending,
    isSending,
    dropped,
    droppedSize,
    droppedApprox,
    dropSource,
    dragging,
    updateState,
    updateInfo,
    updateProgress,
    updateNotice,
    dismissUpdateNotice,
    resetUpdateProgress,
    downloadUpdate,
    applyUpdate,
    cancelUpdate,
    clipboardImages,
    loadingClipboardIds,
    fetchClipboardImage,
    notify,
    act,
    send,
    discard,
    openExternal,
    checkUpdate,
  }
}
