<script setup lang="ts">
import { ref, computed, watch, watchEffect, onBeforeUnmount } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Laptop,
  Smartphone,
  Plus,
  RefreshCw,
  History,
  Monitor,
  Clipboard,
  Ellipsis,
  Globe2,
  X,
  LockKeyhole,
  Files,
  Copy,
  Trash2,
  ChevronRight,
  UploadCloud,
} from 'lucide-vue-next'
import QRCode from 'qrcode'
import { invoke } from '@tauri-apps/api/core'
import type { Credentials, Grant } from './account'
import CenterLogin from './CenterLogin.vue'
import AccountPanel from './AccountPanel.vue'
import Artwork from './Artwork.vue'
import AppTooltip from './components/AppTooltip.vue'
import ClipboardPanel, { type ClipboardDisplayItem } from './components/ClipboardPanel.vue'
import DeviceIdChip from './components/DeviceIdChip.vue'
import ModalSheet from './components/ModalSheet.vue'
import TabBar, { type TabItem } from './components/TabBar.vue'
import TransferCard from './components/TransferCard.vue'
import TransferStage, { type StageMode } from './components/TransferStage.vue'
import DesktopSettings from './components/DesktopSettings.vue'
import DesktopSetup from './components/DesktopSetup.vue'
import { useChrome } from './chrome'
import { useIncomingBatch } from './composables/useIncomingBatch'
import { useDesktop, type Device, type Job } from './desktop'
import { size } from './i18n'
import { formatHistoryTime, groupByDate, type DateGroupKey } from './utils/format'

const props = defineProps<{ settingsOpen?: boolean }>()
const emit = defineEmits<{ 'update:settingsOpen': [value: boolean] }>()

const {
  view: v,
  message,
  clock,
  pending: req,
  host,
  sending,
  dropped,
  droppedSize,
  droppedApprox,
  dropSource,
  dragging,
  updateState,
  updateInfo,
  clipboardImages,
  loadingClipboardIds,
  notify,
  act,
  send,
  discard,
  openExternal,
  checkUpdate,
} = useDesktop()

const { t, locale, te } = useI18n()
const { setSubpage, setHasUpdate } = useChrome()

const login = ref(false)
const page = ref<'home' | 'clipboard' | 'history'>('home')
const clipboardUnread = ref(0)
const clipboardSending = ref(false)
const panel = ref('')
const selected = ref<Device>()
const alias = ref('')
const auto = ref(false)
const qr = ref('')

// Immersive transfer stage state
const stagePeerId = ref('')
const stageDirection = ref<'send' | 'receive'>('send')
const {
  state: incomingBatch,
  start: startIncomingBatch,
  finishItem: finishIncomingBatchItem,
  clear: clearIncomingBatch,
} = useIncomingBatch()
const stageOutcome = ref<{
  mode: Exclude<StageMode, 'idle' | 'active'>
  jobId?: string
  fileName?: string
  totalBytes?: number
  outcomeCount?: number
  outcomeKind?: string
  errorCode?: string
  canReveal?: boolean
  canRetry?: boolean
}>()
let lastActiveJobId = ''
let lastIncomingJobId = ''

function closeSettings() {
  emit('update:settingsOpen', false)
}

const activeJobs = computed(() => v.value?.jobs ?? [])
const recentJobs = computed(() => v.value?.recent ?? [])
const groupedRecentJobs = computed(() => groupByDate(recentJobs.value))
const sendingJob = computed(() => activeJobs.value.find((j) => !j.incoming))
const incomingJob = computed(() => activeJobs.value.find((j) => j.incoming))

const dateGroupLabels: Record<DateGroupKey, string> = {
  today: 'dateToday',
  yesterday: 'dateYesterday',
  earlier: 'dateEarlier',
}

const tabItems = computed<TabItem[]>(() => [
  { key: 'home', label: t('tabDevices'), icon: Monitor },
  {
    key: 'clipboard',
    label: t('tabClipboard'),
    icon: Clipboard,
    badge: clipboardUnread.value || undefined,
  },
  { key: 'history', label: t('tabHistory'), icon: History, badge: activeJobs.value.length || undefined },
])

function switchPage(key: string) {
  if (key === 'home' || key === 'clipboard' || key === 'history') {
    page.value = key
    if (key === 'clipboard') clipboardUnread.value = 0
  }
}

const clipboardItems = computed<ClipboardDisplayItem[]>(() =>
  (v.value?.clipboard ?? []).map((item) => ({
    id: item.id,
    peerName: item.peerName,
    incoming: item.incoming,
    kind: item.kind,
    text: item.text,
    imageUrl: item.hasImage ? clipboardImages.value[item.id] : undefined,
    loading: Boolean(loadingClipboardIds.value[item.id]),
    size: item.size,
    time: item.time,
  })),
)

watch(
  () => v.value?.clipboardSeq,
  (next, prev) => {
    if (next === undefined || prev === undefined || next === prev) return
    const latest = v.value?.clipboard?.[0]
    if (latest?.incoming && page.value !== 'clipboard') {
      clipboardUnread.value += 1
    }
  },
)

const devices = computed(() => {
  const list = [...(v.value?.devices ?? [])]
  return list.sort((a, b) => Number(Boolean(b.route)) - Number(Boolean(a.route)))
})
const onlineCount = computed(() => devices.value.filter((d) => Boolean(d.route)).length)

const droppedSizeLabel = computed(() => {
  const text = size(droppedSize.value)
  return droppedApprox.value ? `≥ ${text}` : text
})

const droppedPreview = computed(() => {
  if (!dropped.value.length) return ''
  const head = dropped.value.slice(0, 8).join('\n')
  return dropped.value.length > 8 ? `${head}\n…` : head
})

const stageDevice = computed(() => devices.value.find((d) => d.id === stagePeerId.value))
const stageActiveJob = computed(() => {
  if (!stagePeerId.value) return undefined
  if (stageDirection.value === 'receive') {
    return incomingJob.value?.peer === stagePeerId.value ? incomingJob.value : undefined
  }
  return sendingJob.value?.peer === stagePeerId.value ? sendingJob.value : undefined
})

const stageMode = computed<StageMode>(() => {
  if (stageActiveJob.value) return 'active'
  if (
    stageDirection.value === 'send' &&
    v.value?.batch?.running &&
    v.value.batch.peer === stagePeerId.value
  ) {
    return 'active'
  }
  if (
    stageDirection.value === 'receive' &&
    incomingBatch.value?.waitingNext &&
    incomingBatch.value.peerId === stagePeerId.value
  ) {
    return 'active'
  }
  if (stageOutcome.value) return stageOutcome.value.mode
  return 'idle'
})

const stageBatchMeta = computed(() => {
  if (stageDirection.value === 'receive') {
    const job = stageActiveJob.value
    const info = job?.batch
    if (info && info.count > 1) {
      const totalBytes = Math.max(info.totalBytes, info.offsetBytes + (job?.size || 0))
      const doneBytes = Math.min(totalBytes, info.offsetBytes + (job?.done || 0))
      return {
        id: info.id,
        index: info.index,
        count: info.count,
        kind: info.kind,
        doneBytes,
        totalBytes,
      }
    }
    const pending = incomingBatch.value
    if (pending && pending.peerId === stagePeerId.value && pending.count > 1) {
      return {
        id: pending.id,
        index: Math.min(pending.index + (pending.waitingNext ? 1 : 0), pending.count),
        count: pending.count,
        kind: pending.kind,
        doneBytes: pending.doneBytes,
        totalBytes: pending.totalBytes,
      }
    }
    return { id: undefined, index: 1, count: 1, kind: undefined, doneBytes: 0, totalBytes: 0 }
  }

  const b = v.value?.batch
  if (!b || b.peer !== stagePeerId.value) {
    return { id: undefined, index: 1, count: 1, kind: undefined, doneBytes: 0, totalBytes: 0 }
  }
  const count = b.items.length
  const sendingIdx = b.items.findIndex((i) => i.status === 'sending')
  const doneCount = b.items.filter((i) => !['queued', 'sending'].includes(i.status)).length
  const index = sendingIdx >= 0 ? sendingIdx + 1 : Math.min(doneCount + 1, count)
  const job = stageActiveJob.value
  const activeContribution =
    job && (job.status === 'sending' || job.status === 'verifying') ? job.done : 0
  const totalBytes = Math.max(b.totalBytes || 0, (b.doneBytes || 0) + (job?.size || 0))
  const doneBytes = Math.min(totalBytes, (b.doneBytes || 0) + activeContribution)
  return {
    id: b.id,
    index,
    count,
    kind: b.kind,
    doneBytes,
    totalBytes,
  }
})

// Background mini-pill when user backed out of an active transfer
const miniJob = computed(() => {
  if (stagePeerId.value) return undefined
  return incomingJob.value || sendingJob.value
})
const miniPercent = computed(() => {
  if (!miniJob.value) return 0
  return Math.min(100, Math.round((miniJob.value.done / (miniJob.value.size || 1)) * 100))
})

// Synchronize unified single-row TitleBar subpage chrome
watchEffect(() => {
  if (!v.value) {
    setSubpage(null)
    return
  }
  if (login.value) {
    setSubpage({
      backLabel: t('back'),
      hideSettings: true,
      onBack: () => {
        login.value = false
      },
    })
    return
  }
  if (props.settingsOpen) {
    setSubpage({
      title: t('settings'),
      hideSettings: true,
      divider: true,
      onBack: closeSettings,
    })
    return
  }
  if (stagePeerId.value && stageDevice.value) {
    setSubpage({
      backLabel: t('back'),
      hideSettings: true,
      onBack: leaveStage,
    })
    return
  }
  setSubpage(null)
})

onBeforeUnmount(() => {
  clearIncomingBatch()
  setSubpage(null)
  setHasUpdate(false)
})

watchEffect(() => {
  setHasUpdate(Boolean(updateInfo.value?.available))
})

const DEFAULT_DEVICE_NAMES = new Set(['我的电脑', 'my computer'])

function isGenericDefaultName(value?: string): boolean {
  const trimmed = value?.trim()
  if (!trimmed) return true
  return DEFAULT_DEVICE_NAMES.has(trimmed.toLowerCase()) || trimmed === t('defaultName')
}

const preferredLoginName = computed(() => {
  const hostName = v.value?.hostname?.trim()
  const current = v.value?.me?.trim()
  if (hostName && isGenericDefaultName(current)) return hostName
  return current || hostName || ''
})

let hostnameAutoSynced = false

watch(
  () => [v.value?.center?.account, v.value?.center?.blocked, v.value?.me, v.value?.hostname] as const,
  ([account, blocked, current, hostName]) => {
    if (hostnameAutoSynced || !account || blocked || !hostName) return
    if (isGenericDefaultName(current) && hostName !== current) {
      hostnameAutoSynced = true
      void rename(hostName).catch(() => {
        hostnameAutoSynced = false
      })
    }
  },
  { immediate: true },
)

const center = async <T = unknown,>(request: object) => {
  const data = await invoke<T>('device', { args: { op: 'center', request } })
  await act('view')
  return data
}

async function signIn(data: Credentials) {
  await center(data)
  page.value = 'home'
  login.value = false
  closeSettings()
  close()
  if (!v.value?.internet) panel.value = 'internet'
}

async function logout() {
  if (v.value?.center?.blocked) await center({ op: 'leave' })
  else await center({ op: 'remove', target: v.value?.id })
  stagePeerId.value = ''
  page.value = 'home'
  closeSettings()
  close()
}

function problem(e: unknown) {
  notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
}

async function refresh() {
  if (v.value?.center) await center({ op: 'list' }).catch(problem)
  await act('refresh')
}

async function rename(nextName: string) {
  await center({ op: 'rename', target: v.value?.id, name: nextName })
}

const issue = () => center<Grant>({ op: 'grant' })
const countdown = (end: number) => Math.max(0, Math.ceil(end - clock.value))
const fmt = (secs: number) =>
  new Date(secs * 1000).toLocaleString(locale.value, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })

const network = () => act('network', { value: !v.value?.internet })
const toggleAutoAll = () => act('autoAll', { value: !(v.value?.autoAll ?? true) })
const toggleAutostart = () => act('autostart', { value: !v.value?.autostart })
const toggleContextMenu = () =>
  act('contextMenu', { value: !v.value?.contextMenu, label: t('contextMenuLabel') })
const updateShortcut = (value: string) => act('shortcut', { value })
const pauseShortcut = (value: boolean) => {
  void invoke('device', { args: { op: 'shortcutPause', value } }).catch(() => {})
}
const toggleAutoUpdate = () => act('autoUpdate', { value: !(v.value?.autoUpdate ?? true) })
const toggleClipboardSync = () =>
  act('clipboardSync', { value: !(v.value?.clipboardSync ?? true) })

async function handleSendClipboardText(text: string) {
  clipboardSending.value = true
  try {
    if (await act('clipboardSend', { kind: 'text/plain', text })) {
      notify(t(onlineCount.value ? 'clipboardSent' : 'clipboardNoOnline'))
    }
  } finally {
    clipboardSending.value = false
  }
}

async function handleSendClipboardImage(_bytes: Uint8Array, dataUrl: string) {
  clipboardSending.value = true
  try {
    if (await act('clipboardSend', { kind: 'image/png', data: dataUrl })) {
      notify(t(onlineCount.value ? 'clipboardSent' : 'clipboardNoOnline'))
    }
  } finally {
    clipboardSending.value = false
  }
}

async function handleCopyClipboard(id: string) {
  if (await act('clipboardCopy', { id })) {
    notify(t('copied'))
  }
}

function handleSaveClipboard(id: string) {
  void act('clipboardSave', { id })
}

function handleRemoveClipboard(id: string) {
  void act('clipboardRemove', { id })
}

function handleClearClipboard() {
  void act('clipboardClear')
}

async function handleCheckUpdate() {
  const info = await checkUpdate(false)
  if (info?.available) {
    panel.value = 'update'
  }
}

function openRepo() {
  void openExternal(v.value?.repoUrl || __REPO_URL__)
}

function openUpdateDownload() {
  const targetUrl = updateInfo.value?.downloadUrl || updateInfo.value?.url || v.value?.repoUrl
  if (targetUrl) void openExternal(targetUrl)
  close()
}

function deviceIcon(kind: string) {
  if (kind === 'phone') return Smartphone
  if (kind === 'web') return Globe2
  if (kind === 'laptop') return Laptop
  return Monitor
}

function deviceMeta(d: Device) {
  if (d.guest || (!v.value?.center && d.kind === 'web')) return t('guest')
  if (d.route) return t(d.route)
  if (d.last) return t('last', { date: fmt(d.last) })
  return t('offline')
}

function canRevealJob(job: Job) {
  return Boolean(job.path) || (job.incoming && job.status === 'done')
}

function openStage(item: Device) {
  closeSettings()
  stagePeerId.value = item.id
  stageOutcome.value = undefined
  if (incomingJob.value?.peer === item.id) {
    stageDirection.value = 'receive'
  } else {
    stageDirection.value = 'send'
  }
  if (dropped.value.length && !sending.value) {
    void send('drop', item.id)
  }
}

function openMiniJob() {
  if (!miniJob.value) return
  closeSettings()
  stagePeerId.value = miniJob.value.peer
  stageDirection.value = miniJob.value.incoming ? 'receive' : 'send'
  stageOutcome.value = undefined
}

function leaveStage() {
  clearIncomingBatch()
  const shouldClearBatch =
    v.value?.batch && !v.value.batch.running && v.value.batch.peer === stagePeerId.value
  stagePeerId.value = ''
  stageOutcome.value = undefined
  if (shouldClearBatch) {
    void act('batchClear')
  }
}

function resetStage() {
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  if (v.value?.batch && !v.value.batch.running) {
    void act('batchClear')
  }
}

function stagePick(op: 'pick' | 'folder') {
  if (!stagePeerId.value || sending.value) return
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  void send(op, stagePeerId.value)
}

function stageCancel() {
  clearIncomingBatch()
  if (stageDirection.value === 'receive' && incomingJob.value) {
    void act('cancel', { id: incomingJob.value.id })
  } else if (v.value?.batch?.running) {
    void act('batchStop')
  } else if (sendingJob.value) {
    void act('cancel', { id: sendingJob.value.id })
  }
}

function stageRetry() {
  if (!stagePeerId.value) return
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  void send('batchRetry', stagePeerId.value)
}

function stageReveal() {
  const id = stageOutcome.value?.jobId
  if (id) void act('reveal', { id })
}

function selectEdit(item: Device) {
  selected.value = item
  alias.value = item.name
  auto.value = item.auto
  panel.value = 'edit'
}

function close() {
  if (panel.value === 'invite') void act('cancelInvite')
  panel.value = ''
}

async function add() {
  if (v.value?.center) {
    panel.value = 'add'
    return
  }
  await inviteGuest()
}

async function inviteGuest() {
  if (await act('invite')) panel.value = 'invite'
}

async function copy() {
  try {
    await navigator.clipboard.writeText(v.value?.invite?.ticket ?? '')
    notify(t('copied'))
  } catch {
    notify(t('error.failed'))
  }
}

async function commit(action: string) {
  const device = selected.value
  if (v.value?.center && device && !device.guest && action !== 'clear') {
    try {
      if (action === 'revoke') await center({ op: 'remove', target: device.id })
      else {
        if (device.name !== alias.value.trim())
          await center({ op: 'rename', target: device.id, name: alias.value.trim() })
        if (
          device.kind !== 'web' &&
          !(await act('preference', { id: device.id, auto: auto.value, name: alias.value.trim() }))
        )
          return
      }
      close()
    } catch (e) {
      problem(e)
    }
    return
  }
  if (await act(action, { id: selected.value?.id ?? '', name: alias.value, auto: auto.value }))
    close()
}

function submitSetup(payload: { mode: 'create' | 'join'; name: string; ticket: string }) {
  void act(payload.mode, { name: payload.name, ticket: payload.ticket, kind: 'desktop' })
}

const modalTitle = computed(() => {
  if (req.value) {
    if (req.value.type === 'verify') return t('verify')
    if (req.value.type === 'offer') return t('incoming')
    return t(req.value.kind === 'web' ? 'guestApproval' : 'approval')
  }
  if (panel.value === 'internet') return t('network')
  if (panel.value === 'add') return t('invite')
  if (panel.value === 'grant') return t('authorize')
  if (panel.value === 'invite') return t('qr')
  if (panel.value === 'clear') return t('clear')
  if (panel.value === 'revoke') return t('remove')
  if (panel.value === 'edit') return t('manage')
  if (panel.value === 'update') return t('updateAvailableTitle')
  return ''
})

// Auto-open immersive receive stage when a new incoming job begins
watch(
  () => incomingJob.value?.id,
  (id) => {
    if (id && id !== lastIncomingJobId && incomingJob.value) {
      const job = incomingJob.value
      lastIncomingJobId = id
      closeSettings()
      close()
      stagePeerId.value = job.peer
      stageDirection.value = 'receive'
      stageOutcome.value = undefined
      startIncomingBatch(job.peer, job.name, job.batch)
    }
  },
)

// Track completion of the job or batch shown on the active TransferStage
watch(
  () => [stageActiveJob.value?.id, recentJobs.value[0]?.id, v.value?.batch?.running] as const,
  ([activeId, , batchRunning], [, , prevBatchRunning]) => {
    if (activeId) {
      lastActiveJobId = activeId
      stageOutcome.value = undefined
      return
    }
    if (!stagePeerId.value) return
    if (
      stageDirection.value === 'send' &&
      batchRunning &&
      v.value?.batch?.peer === stagePeerId.value
    ) {
      return
    }
    if (lastActiveJobId) {
      const finished = recentJobs.value.find((j) => j.id === lastActiveJobId)
      if (finished) {
        lastActiveJobId = ''
        const batch = v.value?.batch
        const failedBatch = batch?.items.find((i) => i.status === 'failed')
        if (finished.incoming && finished.batch && finished.batch.count > 1 && finished.status === 'done') {
          const doneBatch = finishIncomingBatchItem(
            {
              peerId: finished.peer,
              fileName: finished.name,
              size: finished.size,
              batch: finished.batch,
              jobId: finished.id,
            },
            (res) => {
              stageOutcome.value = {
                mode: 'done',
                jobId: res.jobId,
                fileName: res.fileName,
                totalBytes: res.totalBytes,
                outcomeCount: res.outcomeCount,
                outcomeKind: res.outcomeKind,
                canReveal: true,
              }
            },
          )
          if (doneBatch) {
            stageOutcome.value = {
              mode: 'done',
              jobId: doneBatch.jobId,
              fileName: doneBatch.fileName,
              totalBytes: doneBatch.totalBytes,
              outcomeCount: doneBatch.outcomeCount,
              outcomeKind: doneBatch.outcomeKind,
              canReveal: canRevealJob(finished),
            }
          }
          return
        }
        if (finished.incoming) clearIncomingBatch()
        if (finished.status === 'done') {
          const isSendMulti = !finished.incoming && batch && batch.peer === stagePeerId.value && batch.items.length > 1
          const doneItems = isSendMulti ? batch.items.filter((i) => i.status === 'done').length : 1
          stageOutcome.value = {
            mode: 'done',
            jobId: finished.id,
            fileName: finished.name,
            totalBytes: isSendMulti ? batch.totalBytes || finished.size : finished.size,
            outcomeCount: isSendMulti ? doneItems : 1,
            outcomeKind: isSendMulti ? batch.kind : undefined,
            canReveal: canRevealJob(finished),
          }
        } else if (finished.status === 'cancelled' || finished.status === 'denied') {
          stageOutcome.value = {
            mode: 'cancelled',
            jobId: finished.id,
            fileName: finished.name,
            errorCode: finished.status,
            canRetry:
              !finished.incoming &&
              Boolean(batch && !batch.running && batch.items.some((i) => i.status === 'cancelled')),
          }
        } else {
          stageOutcome.value = {
            mode: 'failed',
            jobId: finished.id,
            fileName: finished.name,
            errorCode: failedBatch?.error || 'failed',
            canRetry:
              !finished.incoming &&
              Boolean(batch && !batch.running && batch.items.some((i) => i.status === 'failed')),
          }
        }
        return
      }
    }
    if (
      prevBatchRunning &&
      !batchRunning &&
      v.value?.batch &&
      v.value.batch.peer === stagePeerId.value &&
      !stageOutcome.value
    ) {
      const b = v.value.batch
      const items = b.items
      const failed = items.find((i) => i.status === 'failed')
      const cancelled = items.find((i) => i.status === 'cancelled' || i.status === 'denied')
      const doneItems = items.filter((i) => i.status === 'done')
      const lastDone = doneItems[doneItems.length - 1]
      if (failed) {
        stageOutcome.value = {
          mode: 'failed',
          fileName: failed.name,
          errorCode: failed.error || 'failed',
          canRetry: true,
        }
      } else if (cancelled) {
        stageOutcome.value = {
          mode: 'cancelled',
          fileName: cancelled.name,
          errorCode: cancelled.status,
          canRetry: cancelled.status !== 'denied',
        }
      } else if (lastDone) {
        stageOutcome.value = {
          mode: 'done',
          fileName: lastDone.name,
          totalBytes: b.totalBytes,
          outcomeCount: doneItems.length,
          outcomeKind: b.kind,
        }
      }
    }
  },
)

watch(
  () => v.value?.invite?.ticket,
  async (data) => {
    if (!data) {
      qr.value = ''
      if (panel.value === 'invite') panel.value = ''
      return
    }
    const theme = getComputedStyle(document.documentElement)
    qr.value = await QRCode.toDataURL(data, {
      width: 420,
      margin: 2,
      color: {
        dark: theme.getPropertyValue('--qr-dark').trim(),
        light: theme.getPropertyValue('--qr-light').trim(),
      },
    })
  },
)

watch(
  () => v.value?.center?.blocked,
  (blocked) => {
    if (blocked) {
      stagePeerId.value = ''
      close()
    }
  },
)

watch(dropped, (list) => {
  if (!list.length) return
  if (dropSource.value === 'drop' && stagePeerId.value && !sending.value) {
    stageOutcome.value = undefined
    stageDirection.value = 'send'
    void send('drop', stagePeerId.value)
    return
  }
  stagePeerId.value = ''
  stageOutcome.value = undefined
  page.value = 'home'
  closeSettings()
  close()
})

watch(
  () => props.settingsOpen,
  (open) => {
    if (open) {
      login.value = false
      close()
    }
  },
)
</script>

<template>
  <div v-if="!v" class="centered-view">
    <div class="centered-card is-text-center">
      <p class="info-sub">{{ t('loading') }}</p>
    </div>
  </div>

  <CenterLogin
    v-else-if="login"
    desktop
    hide-back
    :initial-name="preferredLoginName"
    :submit="signIn"
    @back="login = false"
  />

  <section v-else-if="settingsOpen" class="scroll-area">
    <DesktopSettings
      desktop
      :center="v.center"
      :me="v.me"
      :id="v.id"
      :host="host"
      :internet="v.internet"
      :auto-all="v.autoAll ?? true"
      :clipboard-sync="v.clipboardSync ?? true"
      :autostart="v.autostart"
      :context-menu="v.contextMenu"
      :can-context-menu="v.canContextMenu"
      :wake-shortcut="v.wakeShortcut"
      :wake-shortcut-active="v.wakeShortcutActive"
      :auto-update="v.autoUpdate ?? true"
      :version="v.version"
      :update-state="updateState"
      :update-info="updateInfo"
      :inbox="v.inbox"
      :busy="sending"
      :issue="issue"
      :rename="rename"
      :logout="logout"
      @login="
        () => {
          closeSettings()
          login = true
        }
      "
      @toggle-network="network"
      @toggle-auto-all="toggleAutoAll"
      @toggle-clipboard-sync="toggleClipboardSync"
      @toggle-autostart="toggleAutostart"
      @toggle-context-menu="toggleContextMenu"
      @update-shortcut="updateShortcut"
      @pause-shortcut="pauseShortcut"
      @toggle-auto-update="toggleAutoUpdate"
      @check-update="handleCheckUpdate"
      @open-update="panel = 'update'"
      @open-repo="openRepo"
      @open-inbox="act('inbox')"
    />
  </section>

  <section v-else-if="v.center?.blocked" class="centered-view">
    <div class="centered-card is-text-center">
      <h1 class="page-title">{{ t('revoked') }}</h1>
      <button type="button" class="btn btn-primary btn-block" @click="login = true">
        {{ t('signIn') }}
      </button>
      <button type="button" class="btn btn-ghost btn-block" @click="logout().catch(problem)">
        {{ t('localMode') }}
      </button>
    </div>
  </section>

  <section v-else-if="v.revoked" class="centered-view">
    <div class="centered-card is-text-center">
      <h1 class="page-title">{{ t('revoked') }}</h1>
      <button type="button" class="btn btn-primary btn-block" @click="login = true">
        {{ t('signIn') }}
      </button>
      <button type="button" class="btn btn-ghost btn-block" @click="act('reset')">
        {{ t('reset') }}
      </button>
    </div>
  </section>

  <section v-else-if="v.joining != null" class="centered-view">
    <div class="centered-card is-text-center">
      <Artwork />
      <h1 class="page-title">{{ v.joining ? t('verify') : t('connecting') }}</h1>
      <strong v-if="v.joining" class="verify-code">{{ v.joining }}</strong>
      <p class="info-sub">{{ t('wait') }}</p>
    </div>
  </section>

  <DesktopSetup
    v-else-if="!v.me"
    :hostname="v.hostname"
    :internet="v.internet"
    @submit="submitSetup"
    @toggle-network="network"
    @login="login = true"
  />

  <!-- Immersive Single-Device Transfer Stage -->
  <TransferStage
    v-else-if="stagePeerId && stageDevice"
    :peer-name="stageDevice.name"
    :peer-kind="stageDevice.kind"
    :peer-meta="deviceMeta(stageDevice)"
    :peer-online="Boolean(stageDevice.route)"
    :mode="stageMode"
    :incoming="stageDirection === 'receive'"
    :phase="
      stageActiveJob?.status ||
      (stageDirection === 'receive' && incomingBatch?.waitingNext
        ? 'receiving'
        : v.batch?.running
          ? 'packing'
          : undefined)
    "
    :file-name="
      stageActiveJob?.name ||
      (stageDirection === 'receive' && incomingBatch?.waitingNext
        ? incomingBatch.lastFileName
        : undefined) ||
      stageOutcome?.fileName
    "
    :done-bytes="stageActiveJob?.done"
    :total-bytes="stageActiveJob?.size || stageOutcome?.totalBytes"
    :batch-id="stageBatchMeta.id"
    :batch-kind="stageBatchMeta.kind"
    :batch-done-bytes="stageBatchMeta.doneBytes"
    :batch-total-bytes="stageBatchMeta.totalBytes"
    :item-index="stageBatchMeta.index"
    :item-count="stageBatchMeta.count"
    :outcome-count="stageOutcome?.outcomeCount"
    :outcome-kind="stageOutcome?.outcomeKind"
    :error-code="stageOutcome?.errorCode"
    :can-reveal="stageOutcome?.canReveal"
    :can-retry="stageOutcome?.canRetry"
    :drag-active="dragging"
    allow-folder
    @back="leaveStage"
    @pick-files="stagePick('pick')"
    @pick-folder="stagePick('folder')"
    @cancel="stageCancel"
    @retry="stageRetry"
    @reveal="stageReveal"
    @reset="resetStage"
  />

  <template v-else>
    <TabBar
      :model-value="page"
      :tabs="tabItems"
      :label="t('title')"
      @update:model-value="switchPage"
    />

    <div v-if="page === 'home'" class="page-toolbar">
      <span class="page-toolbar-title">
        <template v-if="devices.length">
          {{ t('deviceCount', { n: devices.length }) }}
          <template v-if="onlineCount"> · {{ t('onlineCount', { n: onlineCount }) }}</template>
        </template>
      </span>
      <div class="page-toolbar-actions">
        <AppTooltip :content="t('refresh')">
          <button type="button" class="icon-btn" :aria-label="t('refresh')" @click="refresh">
            <RefreshCw />
          </button>
        </AppTooltip>
        <AppTooltip v-if="host && devices.length" :content="t('invite')">
          <button
            type="button"
            class="icon-btn is-soft"
            :aria-label="t('invite')"
            @click="add"
          >
            <Plus />
          </button>
        </AppTooltip>
      </div>
    </div>

    <div v-else-if="page === 'clipboard' && clipboardItems.length" class="page-toolbar">
      <span class="page-toolbar-title">
        {{ t('clipboardCount', { n: clipboardItems.length }) }}
      </span>
      <div class="page-toolbar-actions">
        <button
          type="button"
          class="toolbar-text-btn is-danger"
          @click="handleClearClipboard"
        >
          <Trash2 />
          <span>{{ t('clear') }}</span>
        </button>
      </div>
    </div>

    <div v-else-if="page === 'history' && recentJobs.length" class="page-toolbar">
      <span class="page-toolbar-title">
        {{ t('recordCount', { n: recentJobs.length }) }}
      </span>
      <div class="page-toolbar-actions">
        <button type="button" class="toolbar-text-btn is-danger" @click="panel = 'clear'">
          <Trash2 />
          <span>{{ t('clear') }}</span>
        </button>
      </div>
    </div>

    <section :key="page" class="scroll-area">
      <div v-if="page === 'home'" class="content-wrap">
        <button v-if="!v.center" type="button" class="banner is-brand" @click="login = true">
          <Globe2 />
          <span class="info">
            <span class="info-title">{{ t('signIn') }}</span>
          </span>
          <ChevronRight />
        </button>

        <button
          v-else-if="v.center.disconnected || v.center.expires <= clock"
          type="button"
          class="banner is-danger"
          @click="refresh"
        >
          <span class="info">{{ t(v.center.expires <= clock ? 'leaseExpired' : 'cached') }}</span>
          <RefreshCw />
        </button>

        <div v-if="dropped.length" class="banner is-brand">
          <Files />
          <div class="info">
            <AppTooltip :content="droppedPreview" block>
              <span class="banner-text">
                {{ t('files', { n: dropped.length }) }} · {{ t('choose') }}
              </span>
            </AppTooltip>
          </div>
          <span class="banner-size-label">{{ droppedSizeLabel }}</span>
          <AppTooltip :content="t('cancel')">
            <button type="button" class="icon-btn" :aria-label="t('cancel')" @click="discard">
              <X />
            </button>
          </AppTooltip>
        </div>

        <div v-if="!devices.length" class="empty-state">
          <Artwork />
          <h2>{{ t('empty') }}</h2>
          <p v-if="!v.center">{{ t('emptyHint') }}</p>
          <button v-if="host" type="button" class="btn btn-primary" @click="add">
            <Plus />{{ t('invite') }}
          </button>
        </div>

        <div v-else class="device-list">
          <div
            v-for="d in devices"
            :key="d.id"
            class="device-row"
            :class="{ 'is-offline': !d.route }"
          >
            <button type="button" class="device-main" @click="openStage(d)">
              <span class="device-avatar" :class="{ 'is-online': Boolean(d.route) }">
                <component :is="deviceIcon(d.kind)" />
              </span>
              <span class="info">
                <AppTooltip :content="d.name" only-when-truncated block>
                  <span class="info-title">{{ d.name }}</span>
                </AppTooltip>
                <span class="info-sub">{{ deviceMeta(d) }}</span>
              </span>
            </button>

            <AppTooltip :content="t('manage')">
              <button
                type="button"
                class="icon-btn device-more"
                :aria-label="t('manage')"
                @click="selectEdit(d)"
              >
                <Ellipsis />
              </button>
            </AppTooltip>
          </div>
        </div>
      </div>

      <div v-else-if="page === 'clipboard'" class="content-wrap">
        <ClipboardPanel
          :items="clipboardItems"
          :sending="clipboardSending"
          can-save
          @send-text="handleSendClipboardText"
          @send-image="handleSendClipboardImage"
          @copy-item="handleCopyClipboard"
          @save-item="handleSaveClipboard"
          @remove-item="handleRemoveClipboard"
          @error="problem"
        />
      </div>

      <div v-else class="content-wrap">
        <div v-if="!activeJobs.length && !recentJobs.length" class="empty-state">
          <div class="empty-icon">
            <History />
          </div>
          <h2>{{ t('emptyHistory') }}</h2>
        </div>

        <template v-else>
          <template v-if="activeJobs.length">
            <div class="section-bar">
              <span class="section-label">{{ t('activeTransfers') }}</span>
            </div>
            <div class="group-card">
              <TransferCard
                v-for="job in activeJobs"
                :key="job.id"
                :name="job.name"
                :bytes="job.size"
                :status="job.status"
                :incoming="job.incoming"
                :done-bytes="job.done"
                active
                @cancel="act('cancel', { id: job.id })"
              />
            </div>
          </template>

          <template v-for="group in groupedRecentJobs" :key="group.key">
            <div class="section-bar">
              <span class="section-label">{{ t(dateGroupLabels[group.key]) }}</span>
            </div>
            <div class="group-card">
              <TransferCard
                v-for="job in group.items"
                :key="job.id"
                :name="job.name"
                :bytes="job.size"
                :time-label="formatHistoryTime(job.time, group.key, locale)"
                :status="job.status"
                :incoming="job.incoming"
                :can-reveal="canRevealJob(job)"
                can-delete
                @reveal="act('reveal', { id: job.id })"
                @remove="act('removeHistory', { id: job.id })"
              />
            </div>
          </template>
        </template>
      </div>
    </section>

    <div v-if="miniJob" class="mini-pill-dock">
      <button type="button" class="mini-transfer-pill" @click="openMiniJob">
        <span class="mini-dot" />
        <span class="mini-name">{{ miniJob.name }}</span>
        <span class="mini-pct">{{ t('status.' + miniJob.status) }} · {{ miniPercent }}%</span>
      </button>
    </div>

    <div class="bottom-dock">
      <footer class="status-foot">
        <LockKeyhole />
        <span>{{ t('e2e') }} · {{ t(v.internet ? 'wan' : 'local') }}</span>
      </footer>
    </div>
  </template>

  <div v-if="dragging && v?.me && !stagePeerId" class="drop-overlay">
    <UploadCloud />
    <span>{{ t('dropRelease') }}</span>
  </div>

  <ModalSheet v-if="req || panel" :title="modalTitle" :dismissible="!req" @close="close">
    <template v-if="req">
      <div class="modal-center">
        <strong class="break">{{ req.name }}</strong>
        <p v-if="req.file" class="info-sub break">
          {{ req.file }} · {{ size(req.size || 0) }}
          <template v-if="req.batch && req.batch.count > 1">
            · {{ t('batchItemTag', { i: req.batch.index, n: req.batch.count }) }}
          </template>
        </p>
        <template v-if="req.code">
          <p v-if="req.type !== 'verify'" class="info-sub">{{ t('verify') }}</p>
          <strong class="verify-code">{{ req.code }}</strong>
        </template>
      </div>
    </template>

    <template v-else-if="panel === 'internet'">
      <p class="modal-copy">{{ t('networkInfo') }}</p>
    </template>

    <template v-else-if="panel === 'add'">
      <div class="stack">
        <button type="button" class="btn btn-primary btn-block" @click="panel = 'grant'">
          {{ t('authorize') }}
        </button>
        <button
          v-if="v?.internet"
          type="button"
          class="btn btn-secondary btn-block"
          @click="inviteGuest"
        >
          {{ t('inviteGuest') }}
        </button>
        <button
          v-else
          type="button"
          class="btn btn-secondary btn-block"
          @click="panel = 'internet'"
        >
          {{ t('enableNetwork') }}
        </button>
      </div>
    </template>

    <AccountPanel
      v-else-if="panel === 'grant' && v?.center && v.me"
      initial-grant
      :center="v.center"
      :me="v.me"
      :device-id="v.id"
      :issue="issue"
      :busy="sending"
      :rename="rename"
      :logout="logout"
    />

    <template v-else-if="panel === 'invite' && v?.invite">
      <div class="modal-center">
        <div v-if="qr" class="qr-frame">
          <img :src="qr" :alt="t('invitation')" />
        </div>
        <template v-if="!v.center">
          <span class="info-sub">{{ t('code') }}</span>
          <strong class="verify-code">{{ v.invite.code }}</strong>
        </template>
        <span class="info-sub">{{ t('time', { n: countdown(v.invite.until) }) }}</span>
      </div>
    </template>

    <template v-else-if="panel === 'clear' || panel === 'revoke'">
      <p class="modal-copy break">
        {{ panel === 'clear' ? t('sureClear') : t('sure', { name: selected?.name }) }}
      </p>
    </template>

    <template v-else-if="panel === 'update' && updateInfo">
      <div class="stack">
        <div class="update-version-row">
          <span class="pill">v{{ updateInfo.current }}</span>
          <ChevronRight class="update-arrow" />
          <span class="pill is-active">v{{ updateInfo.latest }}</span>
        </div>
        <div class="update-notes">
          {{ updateInfo.notes || t('noReleaseNotes') }}
        </div>
      </div>
    </template>

    <template v-else-if="selected && panel === 'edit'">
      <div class="stack">
        <DeviceIdChip :id="selected.id" @copied="notify(t('copied'))" />
        <template v-if="selected.kind !== 'web' || (v?.center && !selected.guest)">
          <label class="field-label">
            {{ t(v?.center ? 'rename' : 'alias') }}
            <input v-model="alias" class="text-input" maxlength="30" />
          </label>
          <button
            v-if="selected.kind !== 'web' && !(v?.autoAll ?? true)"
            type="button"
            class="switch-row"
            role="switch"
            :aria-checked="auto"
            @click="auto = !auto"
          >
            <span>{{ t('auto') }}</span>
            <span class="toggle-track" :class="{ 'is-on': auto }" />
          </button>
        </template>
      </div>
    </template>

    <template
      v-if="
        req ||
        panel === 'internet' ||
        (panel === 'invite' && v?.invite) ||
        panel === 'clear' ||
        panel === 'revoke' ||
        (panel === 'update' && updateInfo) ||
        (selected && panel === 'edit')
      "
      #footer
    >
      <div v-if="req" class="btn-row">
        <button
          type="button"
          class="btn btn-secondary"
          @click="act('answer', { id: req.id, yes: false })"
        >
          {{ t('deny') }}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          @click="act('answer', { id: req.id, yes: true })"
        >
          {{ t(req.file ? 'accept' : 'match') }}
        </button>
      </div>

      <template v-else-if="panel === 'internet'">
        <button
          type="button"
          class="btn btn-primary btn-block"
          @click="
            () => {
              network()
              close()
            }
          "
        >
          {{ t('enableNetwork') }}
        </button>
        <button type="button" class="btn btn-ghost btn-block" @click="close">
          {{ t('local') }}
        </button>
      </template>

      <button
        v-else-if="panel === 'invite' && v?.invite"
        type="button"
        class="btn btn-primary btn-block"
        @click="copy"
      >
        <Copy />{{ t('copy') }}
      </button>

      <div v-else-if="panel === 'clear' || panel === 'revoke'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="close">{{ t('cancel') }}</button>
        <button type="button" class="btn btn-danger" @click="commit(panel)">
          {{ t(panel === 'clear' ? 'clear' : 'remove') }}
        </button>
      </div>

      <template v-else-if="panel === 'update' && updateInfo">
        <button type="button" class="btn btn-primary btn-block" @click="openUpdateDownload">
          {{ t(updateInfo.downloadUrl ? 'downloadUpdate' : 'viewReleasePage') }}
        </button>
        <button type="button" class="btn btn-ghost btn-block" @click="close">
          {{ t('remindLater') }}
        </button>
      </template>

      <template v-else-if="selected && panel === 'edit'">
        <button
          v-if="selected.kind !== 'web' || (v?.center && !selected.guest)"
          type="button"
          class="btn btn-primary btn-block"
          @click="commit('preference')"
        >
          {{ t('save') }}
        </button>
        <button
          v-if="host"
          type="button"
          class="btn btn-ghost is-danger btn-block"
          @click="panel = 'revoke'"
        >
          {{ t('remove') }}
        </button>
      </template>
    </template>
  </ModalSheet>

  <div v-if="message" class="toast" role="status">{{ message }}</div>
</template>

<style scoped>
.modal-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-align: center;
}

.modal-copy {
  margin: 0;
  font-size: 13.5px;
  color: var(--ink-secondary);
  line-height: 1.55;
  text-align: center;
}

.update-version-row {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.update-arrow {
  width: 14px;
  height: 14px;
  color: var(--muted);
}

.update-notes {
  padding: 11px 13px;
  border-radius: 11px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  color: var(--ink-secondary);
  font-size: 12.5px;
  line-height: 1.55;
  white-space: pre-wrap;
  max-height: 180px;
  overflow-y: auto;
}
</style>
