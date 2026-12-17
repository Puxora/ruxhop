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
  Cloud,
  CloudOff,
  Ellipsis,
  Globe,
  X,
  Files,
  Trash2,
  ChevronRight,
  QrCode,
  UploadCloud,
} from 'lucide-vue-next'
import QRCode from 'qrcode'
import { invoke } from '@tauri-apps/api/core'
import type { Credentials, Grant } from './account'
import CenterLogin from './CenterLogin.vue'
import type { LinkProof } from './account'
import Artwork from './Artwork.vue'
import AppTooltip from './components/AppTooltip.vue'
import ClipboardPanel, { type ClipboardDisplayItem } from './components/ClipboardPanel.vue'
import DesktopModals from './components/DesktopModals.vue'
import DeviceIdChip from './components/DeviceIdChip.vue'
import MacSidebar, { type SidebarNavItem } from './components/MacSidebar.vue'
import MacToolbar from './components/MacToolbar.vue'
import TransferCard from './components/TransferCard.vue'
import TransferStage, { type StageMode } from './components/TransferStage.vue'
import DesktopSettings from './components/DesktopSettings.vue'
import WinDesktopWorkspace from './components/win/WinDesktopWorkspace.vue'
import { isMacDesktop, startWindowDrag, useChrome } from './chrome'
import { useAutoRefresh } from './composables/useAutoRefresh'
import { useIncomingBatch, incomingReceipts, type IncomingBatchResult } from './composables/useIncomingBatch'
import { useMacShortcuts } from './composables/useMacShortcuts'
import { sendOutcome } from './utils/sendOutcome'
import { useDesktop, type Device, type Job } from './desktop'
import { linkLabel } from './utils/links'
import { size } from './i18n'
import { formatHistoryTime, formatMiddleEllipsis, groupByDate, type DateGroupKey } from './utils/format'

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
} = useDesktop((job) => receipts.accept(job))

const { t, locale, te } = useI18n()
const { setHasUpdate } = useChrome()
const mac = isMacDesktop()

const login = ref(false)
const choseLocalMode = ref(false)
const page = ref<'home' | 'clipboard' | 'history'>('home')
const clipboardUnread = ref(0)
const clipboardSending = ref(false)
const panel = ref('')
const selected = ref<Device>()
const alias = ref('')
const auto = ref(false)
const joinTicket = ref('')
const qr = ref('')

// Immersive transfer stage state
const stagePeerId = ref('')
const stageDirection = ref<'send' | 'receive'>('send')
const {
  state: incomingBatch,
  start: startIncomingBatch,
  finishItem: finishIncomingBatchItem,
  clear: clearIncomingBatch,
  reset: resetIncomingBatch,
} = useIncomingBatch()
const stageOutcome = ref<{
  mode: Exclude<StageMode, 'idle' | 'active'>
  jobId?: string
  fileName?: string
  totalBytes?: number
  outcomeCount?: number
  expectedCount?: number
  outcomeKind?: string
  errorCode?: string
  canReveal?: boolean
  canRetry?: boolean
}>()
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
  return list.sort((a, b) => Number(b.online) - Number(a.online))
})
const onlineCount = computed(() => devices.value.filter((d) => d.online).length)
const deviceNameById = computed<Record<string, string>>(() => {
  const map: Record<string, string> = {}
  for (const d of devices.value) map[d.id] = d.name
  return map
})

function jobPeerName(job: Job): string {
  return (
    deviceNameById.value[job.peer] ||
    job.peerName ||
    (job.peer ? formatMiddleEllipsis(job.peer, 4, 4) : '')
  )
}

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
const showRootLogin = computed(
  () =>
    Boolean(v.value) &&
    !v.value!.revoked &&
    !v.value!.center?.blocked &&
    v.value!.joining == null &&
    !props.settingsOpen &&
    (!v.value!.me || (!v.value!.center && devices.value.length === 0 && !choseLocalMode.value)),
)
const showLoginScreen = computed(() => login.value || showRootLogin.value)

const showMacSplit = computed(
  () =>
    mac &&
    Boolean(v.value?.me) &&
    !showRootLogin.value &&
    !v.value?.revoked &&
    !v.value?.center?.blocked &&
    v.value?.joining == null,
)

const sidebarItems = computed<SidebarNavItem[]>(() => [
  {
    key: 'home',
    label: t('tabDevices'),
    icon: Monitor,
    subtleCount: onlineCount.value || undefined,
  },
  {
    key: 'clipboard',
    label: t('tabClipboard'),
    icon: Clipboard,
    badge: clipboardUnread.value || undefined,
  },
  {
    key: 'history',
    label: t('tabHistory'),
    icon: History,
    badge: activeJobs.value.length || undefined,
  },
])

const macShowBack = computed(
  () => login.value || Boolean(stagePeerId.value && stageDevice.value),
)

const macBackLabel = computed(() => {
  if (stagePeerId.value && stageDevice.value) return t('tabDevices')
  return t('back')
})

const macHeaderTitle = computed(() => {
  if (login.value) return ''
  if (props.settingsOpen) return t('settings')
  if (page.value === 'clipboard') return t('tabClipboard')
  if (page.value === 'history') return t('history')
  return t('home')
})

const macHeaderSubtitle = computed(() => {
  if (login.value || props.settingsOpen) return ''
  if (page.value === 'home' && devices.value.length) {
    const total = t('deviceCount', { n: devices.value.length })
    return onlineCount.value ? `${total} · ${t('onlineCount', { n: onlineCount.value })}` : total
  }
  if (page.value === 'clipboard' && clipboardItems.value.length) {
    return t('clipboardCount', { n: clipboardItems.value.length })
  }
  if (page.value === 'history' && recentJobs.value.length) {
    return t('recordCount', { n: recentJobs.value.length })
  }
  return ''
})

function handleMacBack() {
  if (login.value) {
    login.value = false
    return
  }
  if (stagePeerId.value) leaveStage()
}

function selectMacTab(key: 'home' | 'clipboard' | 'history') {
  login.value = false
  closeSettings()
  if (stagePeerId.value) leaveStage()
  page.value = key
  if (key === 'clipboard') clipboardUnread.value = 0
}

function openMacSettings() {
  login.value = false
  if (stagePeerId.value) leaveStage()
  emit('update:settingsOpen', true)
}

useMacShortcuts(mac, {
  enabled: showMacSplit,
  blocked: computed(() => Boolean(req.value || panel.value)),
  canBack: macShowBack,
  settingsOpen: computed(() => Boolean(props.settingsOpen)),
  onTab: selectMacTab,
  onSettings: openMacSettings,
  onRefresh: () => {
    void refresh()
  },
  onBack: handleMacBack,
  onCloseSettings: closeSettings,
})

useAutoRefresh(
  () =>
    Boolean(v.value?.me) &&
    !v.value?.revoked &&
    !v.value?.center?.blocked &&
    page.value === 'home' &&
    !props.settingsOpen &&
    !login.value,
  () => {
    if (v.value?.center) void center({ op: 'list' }).catch(() => {})
    void act('refresh')
  },
  page,
)

onBeforeUnmount(() => {
  resetIncomingBatch()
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

async function useLan() {
  choseLocalMode.value = true
  if (v.value?.internet && !(await act('network', { value: false }))) return
  if (!v.value?.me) {
    const localName = preferredLoginName.value || t('defaultName')
    if (!(await act('create', { name: localName, kind: 'desktop' }))) return
  }
  login.value = false
  closeSettings()
  page.value = 'home'
}

async function linkIdentity({ proof, provider }: LinkProof) {
  await center({ op: 'link', proof, provider })
}

async function signIn(data: Credentials) {
  await center(data)
  choseLocalMode.value = false
  page.value = 'home'
  login.value = false
  closeSettings()
  close()
  if (!v.value?.internet) panel.value = 'internet'
}

async function logout() {
  if (v.value?.center?.blocked) await center({ op: 'leave' })
  else await center({ op: 'remove', target: v.value?.id })
  choseLocalMode.value = false
  stagePeerId.value = ''
  page.value = 'home'
  closeSettings()
  close()
}

async function confirmLogout() {
  try {
    await logout()
  } catch (e) {
    problem(e)
  }
}

async function confirmLeaveGroup() {
  if (!(await act('leaveGroup'))) return
  choseLocalMode.value = false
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

const updatePool = async (community: boolean) => {
  await center({ op: 'pool', community })
}
const issue = () => center<Grant>({ op: 'grant' })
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
  const ok = await act('clipboardCopy', { id })
  if (ok) notify(t('copied'))
  return ok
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
  if (kind === 'web') return Globe
  if (kind === 'laptop') return Laptop
  return Monitor
}

function deviceMeta(d: Device) {
  if (d.guest || (!v.value?.center && d.kind === 'web')) return t('guest')
  if (d.online) return d.link ? linkLabel(d.link, t) : t('detecting')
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

function selectRemove(item: Device) {
  selected.value = item
  panel.value = 'revoke'
}

async function ensureLanCode(): Promise<boolean> {
  if (!v.value?.me) {
    const localName = preferredLoginName.value || t('defaultName')
    if (!(await act('create', { name: localName, kind: 'desktop' }))) return false
  }
  return act('invite')
}

async function joinWithTicket(ticket: string) {
  const clean = ticket.trim()
  if (!clean) return false
  const localName = v.value?.me?.trim() || preferredLoginName.value || t('defaultName')
  return act('join', { name: localName, kind: 'desktop', ticket: clean })
}

function close() {
  if (panel.value === 'invite') void act('cancelInvite')
  panel.value = ''
}

async function add() {
  if (v.value?.center) {
    panel.value = v.value.center.relay && v.value.internet ? 'grant' : 'add'
    return
  }
  await inviteGuest()
}

async function inviteGuest() {
  if (await act('invite')) panel.value = 'invite'
}

function openJoinModal() {
  joinTicket.value = ''
  panel.value = 'join'
}

async function submitJoin() {
  const ticket = joinTicket.value.trim()
  if (!ticket) return
  const localName = v.value?.me?.trim() || preferredLoginName.value || t('defaultName')
  if (await act('join', { name: localName, kind: 'desktop', ticket })) {
    joinTicket.value = ''
    panel.value = ''
  }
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
  if (panel.value === 'join') return t('join')
  if (panel.value === 'clear') return t('clear')
  if (panel.value === 'revoke') return t('remove')
  if (panel.value === 'logout') return t('signOut')
  if (panel.value === 'leaveGroup') return t('leaveGroup')
  if (panel.value === 'edit') return t('manage')
  if (panel.value === 'update') return t('updateAvailableTitle')
  return ''
})

// A receipt may arrive before the first progress snapshot for a small photo.
function showIncoming(job: Job) {
  closeSettings()
  close()
  stagePeerId.value = job.peer
  stageDirection.value = 'receive'
  stageOutcome.value = undefined
}

function showBatchResult(result: IncomingBatchResult) {
  stageOutcome.value = { mode: 'done', ...result, canReveal: true }
}

const receipts = incomingReceipts((job) => {
  const successful = job.status === 'done'
  const active = incomingJob.value
  const visible = lastIncomingJobId !== job.id ||
    (stageDirection.value === 'receive' && stagePeerId.value === job.peer)
  const result = finishIncomingBatchItem(
    { peerId: job.peer, fileName: job.name, size: job.size, batch: job.batch, jobId: job.id },
    (summary) => {
      if (stagePeerId.value === job.peer && stageDirection.value === 'receive') showBatchResult(summary)
    },
    successful,
  )
  if (!visible || (active && active.id !== job.id && !receipts.completed(active.id))) return
  if (lastIncomingJobId !== job.id) showIncoming(job)
  if (result) {
    showBatchResult(result)
  } else if (!successful || !job.batch || job.batch.count <= 1) {
    stageOutcome.value = {
      mode: successful ? 'done' : job.status === 'denied' || job.status === 'cancelled' ? job.status : 'failed',
      jobId: job.id,
      fileName: job.name,
      totalBytes: job.size,
      errorCode: successful ? undefined : job.status,
      canReveal: successful && canRevealJob(job),
    }
  }
})

watch(v, (view) => {
  if (!view) return
  receipts.sync(view.recent)
  const job = incomingJob.value
  if (job && job.id !== lastIncomingJobId && !receipts.completed(job.id)) {
    lastIncomingJobId = job.id
    showIncoming(job)
    startIncomingBatch(job.peer, job.name, job.batch)
  }
})

watch(
  () => [v.value?.batch?.id, v.value?.batch?.running, sending.value] as const,
  ([id, running], [previous, wasRunning, wasSending]) => {
    const b = v.value?.batch
    if (!b || stageDirection.value !== 'send' || b.peer !== stagePeerId.value) return
    if (running) {
      stageOutcome.value = undefined
    } else if (id !== previous || wasRunning || wasSending) {
      stageOutcome.value = sendOutcome(b)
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
  <WinDesktopWorkspace
    v-if="!mac"
    :view="v"
    :devices="devices"
    :active-jobs="activeJobs"
    :recent-jobs="recentJobs"
    :grouped-recent-jobs="groupedRecentJobs"
    :clipboard-items="clipboardItems"
    :clipboard-unread="clipboardUnread"
    :clipboard-sending="clipboardSending"
    :host="host"
    :sending="sending"
    :clock="clock"
    :message="message"
    :preferred-name="preferredLoginName"
    :dropped="dropped"
    :dropped-size-label="droppedSizeLabel"
    :dropped-preview="droppedPreview"
    :dragging="dragging"
    :update-state="updateState"
    :update-info="updateInfo"
    :has-update="Boolean(updateInfo?.available)"
    :settings-open="Boolean(settingsOpen)"
    :stage-device="stageDevice"
    :stage-mode="stageMode"
    :stage-direction="stageDirection"
    :stage-active-job="stageActiveJob"
    :stage-batch-meta="stageBatchMeta"
    :stage-outcome="stageOutcome"
    :mini-job="miniJob"
    :mini-percent="miniPercent"
    :device-meta="deviceMeta"
    :job-peer-name="jobPeerName"
    :can-reveal-job="canRevealJob"
    :ensure-lan-code="ensureLanCode"
    :issue-grant="issue"
    :sign-in="signIn"
    :link-identity="linkIdentity"
    :update-pool="updatePool"
    :rename="rename"
    :logout="logout"
    :join-with-ticket="joinWithTicket"
    :copy-clipboard="handleCopyClipboard"
    @update:settings-open="emit('update:settingsOpen', $event)"
    @clear-clipboard-unread="clipboardUnread = 0"
    @open-device="openStage"
    @leave-stage="leaveStage"
    @pick-files="stagePick('pick')"
    @pick-folder="stagePick('folder')"
    @cancel-transfer="stageCancel"
    @retry-transfer="stageRetry"
    @reveal-transfer="stageReveal"
    @reset-transfer="resetStage"
    @open-mini-job="openMiniJob"
    @discard-drop="discard"
    @edit-device="selectEdit"
    @remove-device="selectRemove"
    @send-clipboard-text="handleSendClipboardText"
    @send-clipboard-image="handleSendClipboardImage"
    @save-clipboard="handleSaveClipboard"
    @remove-clipboard="handleRemoveClipboard"
    @clear-clipboard="handleClearClipboard"
    @clipboard-error="problem"
    @cancel-job="(id) => act('cancel', { id })"
    @reveal-job="(id) => act('reveal', { id })"
    @delete-job="(id) => act('removeHistory', { id })"
    @request-clear-history="panel = 'clear'"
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
    @authorize="panel = 'grant'"
    @request-logout="panel = 'logout'"
    @request-leave-group="panel = 'leaveGroup'"
    @reset-local="act('reset')"
    @notify="notify"
  />

  <div v-else :class="showMacSplit ? 'mac-workspace' : 'shell-workspace'">
    <MacSidebar
      v-if="showMacSplit"
      :active-key="page"
      :items="sidebarItems"
      :settings-open="settingsOpen"
      :has-update="Boolean(updateInfo?.available)"
      :internet="v?.internet"
      :mini-name="miniJob?.name"
      :mini-status="miniJob ? `${t('status.' + miniJob.status)} · ${miniPercent}%` : undefined"
      @select="selectMacTab"
      @open-settings="openMacSettings"
      @open-mini-job="openMiniJob"
    />

    <div :class="showMacSplit ? 'mac-main' : 'shell-workspace'">
      <header
        v-if="mac && !showMacSplit"
        class="mac-standalone-bar window-drag-region"
        @mousedown="startWindowDrag"
      >
        <div class="mac-standalone-brand">
          <img src="/ruxhop.png" alt="" class="mac-standalone-logo" draggable="false" />
          <span class="mac-standalone-name">{{ t('title') }}</span>
        </div>
      </header>

      <MacToolbar
        v-else-if="showMacSplit"
        :title="macHeaderTitle"
        :subtitle="macHeaderSubtitle"
        :show-back="macShowBack"
        :back-label="macBackLabel"
        :divider="!stagePeerId && !login"
        @back="handleMacBack"
      >
        <template #actions>
          <template v-if="stagePeerId && stageDevice">
            <AppTooltip :content="t('manage')" placement="bottom">
              <button
                type="button"
                class="icon-btn"
                :aria-label="t('manage')"
                @click="selectEdit(stageDevice)"
              >
                <Ellipsis />
              </button>
            </AppTooltip>
          </template>
          <template v-else-if="!settingsOpen && !login && page === 'home'">
            <AppTooltip v-if="host && devices.length" :content="t('invite')" placement="bottom">
              <button
                type="button"
                class="icon-btn"
                :aria-label="t('invite')"
                @click="add"
              >
                <Plus />
              </button>
            </AppTooltip>
          </template>
          <button
            v-else-if="!settingsOpen && !login && page === 'clipboard' && clipboardItems.length"
            type="button"
            class="toolbar-text-btn is-danger"
            @click="handleClearClipboard"
          >
            <Trash2 />
            <span>{{ t('clear') }}</span>
          </button>
          <button
            v-else-if="!settingsOpen && !login && page === 'history' && recentJobs.length"
            type="button"
            class="toolbar-text-btn is-danger"
            @click="panel = 'clear'"
          >
            <Trash2 />
            <span>{{ t('clear') }}</span>
          </button>
        </template>
      </MacToolbar>

      <div v-if="!v" class="centered-view">
        <div class="centered-card is-text-center">
          <p class="info-sub">{{ t('loading') }}</p>
        </div>
      </div>

      <CenterLogin
        v-else-if="showLoginScreen"
        desktop
        :hide-back="!mac || showMacSplit || showRootLogin"
        :initial-name="preferredLoginName"
        :submit="signIn"
        :allow-local="!v.center && !v.revoked"
        @local="useLan"
        @back="login = false"
      />

  <section v-else-if="settingsOpen" class="scroll-area">
    <DesktopSettings
      desktop
      :center="v.center"
      :update-pool="updatePool"
      :link-identity="linkIdentity"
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
      :can-leave-group="!v.center && Boolean(v.me) && devices.length > 0"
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
      @authorize="panel = 'grant'"
      @request-logout="panel = 'logout'"
      @request-leave-group="panel = 'leaveGroup'"
    />
  </section>

  <section v-else-if="v.center?.blocked" class="centered-view">
    <div class="centered-card is-text-center surface-card">
      <h1 class="page-title">{{ t('revoked') }}</h1>
      <div class="btn-row">
        <button type="button" class="btn btn-secondary" @click="logout().catch(problem)">
          {{ t('localMode') }}
        </button>
        <button type="button" class="btn btn-primary" @click="login = true">
          {{ t('signIn') }}
        </button>
      </div>
    </div>
  </section>

  <section v-else-if="v.revoked" class="centered-view">
    <div class="centered-card is-text-center surface-card">
      <h1 class="page-title">{{ t('revoked') }}</h1>
      <div class="btn-row">
        <button type="button" class="btn btn-secondary" @click="act('reset')">
          {{ t('reset') }}
        </button>
        <button type="button" class="btn btn-primary" @click="login = true">
          {{ t('signIn') }}
        </button>
      </div>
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

  <!-- Immersive Single-Device Transfer Stage -->
  <TransferStage
    v-else-if="stagePeerId && stageDevice"
    :peer-name="stageDevice.name"
    :peer-kind="stageDevice.kind"
    :peer-meta="deviceMeta(stageDevice)"
    :peer-online="stageDevice.online"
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
    :expected-count="stageOutcome?.expectedCount"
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
    <section :key="page" class="scroll-area">
      <div v-if="page === 'home'" class="content-wrap" :class="{ 'is-empty-home': !devices.length }">
        <button v-if="!v.center" type="button" class="center-entry-card" @click="login = true">
          <span class="center-entry-icon" aria-hidden="true">
            <Cloud />
          </span>
          <span class="info">
            <span class="info-title">{{ t('signIn') }}</span>
          </span>
          <ChevronRight class="center-entry-chevron" />
        </button>

        <button
          v-else-if="v.center.disconnected || v.center.expires <= clock"
          type="button"
          class="banner is-notice"
          :class="{ 'is-expired': v.center.expires <= clock }"
          @click="refresh"
        >
          <span class="notice-icon" aria-hidden="true">
            <CloudOff />
          </span>
          <span class="info banner-text">
            {{ t(v.center.expires <= clock ? 'leaseExpired' : 'cached') }}
          </span>
          <span class="notice-action">{{ t('retry') }}</span>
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

        <div v-if="!showMacSplit && devices.length" class="section-bar">
          <span class="section-label">
            {{ t('deviceCount', { n: devices.length }) }}
            <template v-if="onlineCount"> · {{ t('onlineCount', { n: onlineCount }) }}</template>
          </span>
        </div>

        <div class="device-list">
          <DeviceIdChip
            :key="v.id"
            :id="v.id"
            :local-name="v.me"
            :status-text="`${t('online')} · ${t(v.internet ? 'wan' : 'local')}`"
            online
            @copied="notify(t('copied'))"
            @failed="notify(t('copyFailed'))"
          >
            <Monitor />
          </DeviceIdChip>
          <div
            v-for="d in devices"
            :key="d.id"
            class="device-row"
            :class="{ 'is-offline': !d.online }"
          >
            <button type="button" class="device-main" @click="openStage(d)">
              <span class="device-avatar" :class="{ 'is-online': d.online }">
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

        <div v-if="!devices.length" class="empty-state">
          <Artwork />
          <h2>{{ t('empty') }}</h2>
          <div class="empty-actions">
            <button v-if="host" type="button" class="btn btn-primary" @click="add">
              <Plus />{{ t('invite') }}
            </button>
            <button v-if="!v.center" type="button" class="btn btn-secondary" @click="openJoinModal">
              <QrCode />{{ t('joinDevice') }}
            </button>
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
          :copy-item="handleCopyClipboard"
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
                :peer-name="jobPeerName(job)"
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
                :peer-name="jobPeerName(job)"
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
  </template>
    </div>
  </div>

  <div v-if="dragging && v?.me && !stagePeerId" class="drop-overlay">
    <UploadCloud />
    <span>{{ t('dropRelease') }}</span>
  </div>

  <DesktopModals
    :req="req"
    v-model:panel="panel"
    :modal-title="modalTitle"
    :view="v"
    :devices="devices"
    :selected="selected"
    v-model:alias="alias"
    v-model:auto="auto"
    v-model:join-ticket="joinTicket"
    :host="host"
    :sending="sending"
    :qr="qr"
    :clock="clock"
    :update-info="updateInfo"
    :issue="issue"
    :rename="rename"
    :logout="logout"
    @close="close"
    @answer="(id, yes) => act('answer', { id, yes })"
    @enable-network="
      () => {
        network()
        close()
      }
    "
    @invite-guest="inviteGuest"
    @copy-invite="copy"
    @submit-join="submitJoin"
    @commit="commit"
    @confirm-logout="confirmLogout"
    @confirm-leave-group="confirmLeaveGroup"
    @open-update-download="openUpdateDownload"
    @notify="notify"
  />

  <div v-if="mac && message" class="toast" role="status">{{ message }}</div>
</template>
