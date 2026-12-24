<script setup lang="ts">
import { ref, computed, watch, watchEffect, onBeforeUnmount } from 'vue'
import { useI18n } from 'vue-i18n'
import { UploadCloud } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { invoke } from '@tauri-apps/api/core'
import type { Center, ConnectionInvite, Credentials, LinkProof } from './account'
import type { ClipboardDisplayItem } from './components/ClipboardPanel.vue'
import DesktopModals from './components/DesktopModals.vue'
import type { StageMode } from './components/TransferStage.vue'
import WinDesktopWorkspace from './components/win/WinDesktopWorkspace.vue'
import type { WinNavKey } from './components/win/WinShell.vue'
import { isMacDesktop, useChrome } from './chrome'
import { useAutoRefresh } from './composables/useAutoRefresh'
import { useDesktopGrants } from './composables/useDesktopGrants'
import { useDeviceOrder } from './composables/useDeviceOrder'
import { useIncomingBatch, incomingReceipts, type IncomingBatchResult } from './composables/useIncomingBatch'
import { incomingBytes, summarizeBatch } from './utils/transfers'
import { sendOutcome } from './utils/sendOutcome'
import { useDesktop, type Device, type Job } from './desktop'
import { centerLinkContext, normalizeCenterUrl, useServiceConfig } from './composables/useServiceConfig'
import { connectionLink, parseConnectionCode } from './utils/connectionCode'
import { linkLabel } from './utils/links'
import { size } from './i18n'
import { formatMiddleEllipsis, groupByDate } from './utils/format'

const props = defineProps<{ settingsOpen?: boolean }>()
const emit = defineEmits<{ 'update:settingsOpen': [value: boolean] }>()

const {
  view: v,
  updateView,
  message,
  clock,
  pending: req,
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

const activeNav = ref<WinNavKey>('home')
const clipboardUnread = ref(0)
const clipboardSending = ref(false)
let signingIn = false
const loggingOut = ref(false)
const logoutError = ref('')
let unconfirmedLogout: Pick<Center, 'url' | 'account'> | undefined
const panel = ref('')
const selected = ref<Device>()
const alias = ref('')
const auto = ref(false)
const joinTicket = ref('')
const qr = ref('')
const { activeCenterUrl } = useServiceConfig()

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
const stageBatch = computed(() => v.value?.batches?.find(batch => batch.peer === stagePeerId.value))
const sendingJob = computed(() => activeJobs.value.find((j) => !j.incoming))
const incomingJob = computed(() =>
  activeJobs.value.find(j => j.incoming && j.peer === stagePeerId.value) ||
  activeJobs.value.find(j => j.incoming))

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
    if (latest?.incoming && activeNav.value !== 'clipboard') {
      clipboardUnread.value += 1
    }
  },
)

const devices = useDeviceOrder(
  () => v.value?.devices ?? [],
  () => {
    const view = v.value
    if (!view || view.revoked) return
    const center = view.center
    if (center) {
      if (!center.blocked && !center.temporary) return ['center', center.url, center.account]
    } else if (view.owner) {
      return ['local', view.owner]
    }
  },
)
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
  const matching = activeJobs.value.filter(job => job.peer === stagePeerId.value &&
    job.incoming === (stageDirection.value === 'receive'))
  return matching.find(job => job.status === 'sending' || job.status === 'receiving') ?? matching[0]
})

const stageMode = computed<StageMode>(() => {
  if (stageActiveJob.value) return 'active'
  if (
    stageDirection.value === 'send' &&
    stageBatch.value?.running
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
    if (job && info && info.count > 1) {
      const totalBytes = Math.max(info.totalBytes, info.offsetBytes + (job?.size || 0))
      const doneBytes = Math.min(totalBytes, incomingBytes(job, activeJobs.value, recentJobs.value))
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

  const b = stageBatch.value
  return b ? summarizeBatch(b, activeJobs.value)
    : { id: undefined, index: 1, count: 1, kind: undefined, doneBytes: 0, totalBytes: 0 }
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

useAutoRefresh(
  () =>
    Boolean(v.value?.me) &&
    !v.value?.revoked &&
    !v.value?.center?.blocked &&
    activeNav.value === 'devices' &&
    !props.settingsOpen,
  () => {
    void act('resume')
  },
  activeNav,
  800,
)

watch(
  () =>
    activeNav.value === 'devices' &&
    !props.settingsOpen &&
    Boolean(v.value?.center && !v.value.center.blocked && !v.value.center.watchEnabled),
  (visible, _previous, onCleanup) => {
    if (!visible) return
    // Ask the background heartbeat for a roster without blocking sign-in or sign-out.
    const timer = window.setInterval(() => {
      if (!document.hidden) void act('refreshDirectory')
    }, 5_000)
    onCleanup(() => window.clearInterval(timer))
  },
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
  [
    () => v.value?.center?.account,
    () => v.value?.center?.blocked,
    () => v.value?.me,
    () => v.value?.hostname,
  ],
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

async function linkIdentity({ proof, provider }: LinkProof) {
  await center({ op: 'link', proof, provider })
}

async function signIn(data: Credentials) {
  if (signingIn || loggingOut.value) throw 'busy'
  signingIn = true
  try {
    const previous = v.value?.center
    clearGrants()
    try {
      await center(data)
    } catch (error) {
      // The registration can be stored before a subsequent transport rebind fails.
      await act('view')
      const current = v.value?.center
      if (
        (previous && !previous.blocked) ||
        !current ||
        current.blocked ||
        current.url !== normalizeCenterUrl(data.url)
      ) {
        throw error
      }
    }
    unconfirmedLogout = undefined
    closeSettings()
    close()
    void act('refresh')
    if (!v.value?.internet) panel.value = 'internet'
  } finally {
    signingIn = false
  }
}

function sameCenterAccount(first: Pick<Center, 'url' | 'account'>, second: Center) {
  return first.url === second.url && first.account === second.account
}

async function logout(fromBackground = false) {
  if (loggingOut.value) return
  loggingOut.value = true
  clearGrants()
  try {
    const view = v.value
    if (view?.center) {
      const session = view.center
      const request = session.blocked ? { op: 'leave' } : { op: 'remove', target: view.id }
      try {
        await updateView('center', { request })
      } catch (error) {
        if (!session.blocked && (error === 'centerTimeout' || error === 'centerOffline')) {
          unconfirmedLogout = { url: session.url, account: session.account }
        }
        if (!(await act('view'))) throw error
        const current = v.value?.center
        if (current) {
          if (!session.blocked && current.blocked && sameCenterAccount(session, current)) {
            await updateView('center', { request: { op: 'leave' } })
          } else {
            throw error
          }
        }
      }
    }
    unconfirmedLogout = undefined
    stagePeerId.value = ''
    closeSettings()
    if (panel.value === 'logout') {
      logoutError.value = ''
      panel.value = ''
    } else if (!fromBackground) close()
  } finally {
    loggingOut.value = false
  }
}

function requestLogout() {
  logoutError.value = ''
  panel.value = 'logout'
}

function logoutErrorMessage(error: unknown) {
  if (unconfirmedLogout && (error === 'centerTimeout' || error === 'centerOffline')) {
    return t('signOutUnconfirmed')
  }
  const key = typeof error === 'string' ? `error.${error}` : ''
  return t(key && error !== 'failed' && te(key) ? key : 'signOutFailed')
}

async function confirmLogout() {
  if (loggingOut.value) return
  logoutError.value = ''
  try {
    await logout()
  } catch (error) {
    logoutError.value = logoutErrorMessage(error)
  }
}

watch(
  () => v.value?.center,
  (current, previous) => {
    if (loggingOut.value) return
    if (!current) {
      unconfirmedLogout = undefined
      if (previous && panel.value === 'logout') {
        logoutError.value = ''
        panel.value = ''
      }
    } else if (unconfirmedLogout && current.blocked && sameCenterAccount(unconfirmedLogout, current)) {
      // A background roster check can confirm a removal after the dialog timed out.
      const pending = unconfirmedLogout
      unconfirmedLogout = undefined
      void logout(true).catch((error) => {
        if (error === 'busy' && v.value?.center?.blocked && sameCenterAccount(pending, v.value.center)) {
          unconfirmedLogout = pending
        } else if (panel.value === 'logout') {
          logoutError.value = logoutErrorMessage(error)
        } else {
          notify(logoutErrorMessage(error))
        }
      })
    }
  },
)

async function confirmLeaveGroup() {
  if (!(await act('leaveGroup'))) return
  stagePeerId.value = ''
  closeSettings()
  close()
}

function problem(e: unknown) {
  notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
}

async function refresh() {
  if (v.value?.center && !v.value.center.blocked) {
    try {
      await center({ op: 'list' })
    } catch (error) {
      problem(error)
    }
  }
  await act('refresh')
}

async function rename(nextName: string) {
  await center({ op: 'rename', target: v.value?.id, name: nextName })
}

const updatePool = async (community: boolean) => {
  await center({ op: 'pool', community })
}
const { issue, clear: clearGrants } = useDesktopGrants(
  () => v.value,
  () => invoke<ConnectionInvite>('device', { args: { op: 'center', request: { op: 'connection' } } }),
)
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

function openUpdateModal() {
  dismissUpdateNotice()
  resetUpdateProgress()
  panel.value = 'update'
}

function openUpdateDownload() {
  const targetUrl = updateInfo.value?.downloadUrl || updateInfo.value?.url || v.value?.repoUrl
  if (targetUrl) void openExternal(targetUrl)
  close()
}

function openUpdateRelease() {
  const targetUrl = updateInfo.value?.url || v.value?.repoUrl
  if (targetUrl) void openExternal(targetUrl)
}

function deviceMeta(d: Device) {
  if (d.guest || (!v.value?.center && d.kind === 'web')) return t('guest')
  if (d.online && d.link?.route) return linkLabel(d.link, t, centerLinkContext(v.value?.center))
  if (d.centerOnline) return t('centerConnectionUnconfirmed')
  if (d.online) return t('connectionUnconfirmed')
  if (d.probing && !d.last) return t('detecting')
  if (d.last) return t('last', { date: fmt(d.last) })
  return t('offline')
}

function canRevealJob(job: Job) {
  return Boolean(job.path) || (job.incoming && job.status === 'done')
}

function reorderDevices(fromId: string, toId: string) {
  devices.move(fromId, toId)
}

async function copyJobImage(id: string) {
  if (await act('historyCopyImage', { id })) {
    notify(t('imageCopied'))
  }
}

async function copyJobPath(id: string) {
  if (await act('historyCopyPath', { id })) {
    notify(t('pathCopied'))
  }
}

function openStage(item: Device) {
  closeSettings()
  stagePeerId.value = item.id
  stageOutcome.value = undefined
  if (!item.online) void act('refresh')
  if (!isSending(item.id) && !dropped.value.length && activeJobs.value.some(j => j.incoming && j.peer === item.id)) {
    stageDirection.value = 'receive'
  } else {
    stageDirection.value = 'send'
  }
  if (dropped.value.length && !isSending(item.id)) {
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
  stagePeerId.value = ''
  stageOutcome.value = undefined
}

function resetStage() {
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  if (stageBatch.value && !stageBatch.value.running) {
    void act('batchClear', { id: stagePeerId.value, batchId: stageBatch.value.id })
  }
}

function stagePick(op: 'pick' | 'folder') {
  if (!stagePeerId.value || isSending(stagePeerId.value)) return
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  void send(op, stagePeerId.value)
}

function stageCancel() {
  clearIncomingBatch()
  if (stageDirection.value === 'send' && stageBatch.value?.running) {
    void act('batchStop', { id: stageBatch.value.id })
  } else if (stageActiveJob.value) {
    void act('cancelBatch', { id: stageActiveJob.value.id })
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

async function ensureLanCode(fresh = false): Promise<boolean> {
  if (!v.value?.me) {
    const localName = preferredLoginName.value || t('defaultName')
    if (!(await act('create', { name: localName, kind: 'desktop' }))) return false
  }
  if (v.value?.internet && activeCenterUrl.value) {
    try {
      await center({ op: 'connectionPeer', url: normalizeCenterUrl(activeCenterUrl.value), fresh })
      return true
    } catch {
      await act('view')
      if (v.value?.invite && !v.value.invite.guest) return true
    }
  }
  return act(fresh ? 'invite' : 'keepInvite')
}

async function connectShort(code: string, name: string, origin?: string) {
  const address = origin ?? v.value?.center?.url ?? activeCenterUrl.value
  let url: string | undefined
  try {
    if (address) url = normalizeCenterUrl(address)
  } catch (error) {
    if (origin) throw error
  }
  const result = await center<{ guest?: boolean }>({
    op: 'connect', url, code, name, kind: 'desktop', centerOnly: Boolean(origin),
  })
  if (result.guest && url) await openExternal(connectionLink(url, code))
  return true
}

async function joinWithTicket(ticket: string) {
  const clean = ticket.trim()
  if (!clean) return false
  const localName = v.value?.me?.trim() || preferredLoginName.value || t('defaultName')
  return act('join', { name: localName, kind: 'desktop', ticket: clean })
}

function close() {
  if (panel.value === 'logout' && loggingOut.value) return
  if (panel.value === 'invite') void act('cancelInvite')
  panel.value = ''
}

async function inviteGuest() {
  try {
    const address = v.value?.center?.url ?? activeCenterUrl.value
    await center({ op: 'connectionPeer', url: normalizeCenterUrl(address), guest: true, fresh: true })
    panel.value = 'invite'
  } catch (error) {
    const key = typeof error === 'string' && te('error.' + error) ? 'error.' + error : 'error.failed'
    notify(t(key))
  }
}

async function submitJoin() {
  const ticket = joinTicket.value.trim()
  if (!ticket) return
  const localName = v.value?.me?.trim() || preferredLoginName.value || t('defaultName')
  try {
    const parsed = parseConnectionCode(ticket)
    const joined = parsed?.kind === 'short'
      ? await connectShort(parsed.code, localName, parsed.url)
      : await joinWithTicket(parsed?.kind === 'lan' ? parsed.code : ticket)
    if (joined) {
      joinTicket.value = ''
      panel.value = ''
    }
  } catch (error) {
    const key = typeof error === 'string' && te('error.' + error) ? 'error.' + error : 'error.failed'
    notify(t(key))
  }
}

async function copy() {
  try {
    await navigator.clipboard.writeText(v.value?.invite?.code ?? '')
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
  if ((stagePeerId.value && (stagePeerId.value !== job.peer || stageDirection.value === 'send')) ||
      (!stagePeerId.value && sending.value) || activeNav.value !== 'devices' || props.settingsOpen || panel.value) return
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
  const active = activeJobs.value.find(j => j.incoming && j.peer === job.peer && j.id !== job.id &&
    !receipts.completed(j.id) && j.batch?.id === job.batch?.id)
  const visible = lastIncomingJobId !== job.id ||
    (stageDirection.value === 'receive' && stagePeerId.value === job.peer)
  const result = finishIncomingBatchItem(
    { peerId: job.peer, fileName: job.name, size: job.size, batch: job.batch, jobId: job.id },
    (summary) => {
      if (stagePeerId.value === job.peer && stageDirection.value === 'receive') showBatchResult(summary)
    },
    successful,
  )
  if (!visible || active) return
  if (lastIncomingJobId !== job.id) showIncoming(job)
  if (stagePeerId.value !== job.peer || stageDirection.value !== 'receive') return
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
  [() => stageBatch.value?.id, () => stageBatch.value?.running, () => isSending(stagePeerId.value)],
  ([id, running], [previous, wasRunning, wasSending]) => {
    const b = stageBatch.value
    if (!b || stageDirection.value !== 'send' || b.peer !== stagePeerId.value) return
    if (running) {
      stageOutcome.value = undefined
    } else if (id !== previous || wasRunning || wasSending) {
      stageOutcome.value = sendOutcome(b)
    }
  },
)

watch(
  () => {
    const invite = v.value?.invite
    return invite?.url ? connectionLink(invite.url, invite.code) : invite?.ticket
  },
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
      if (panel.value === 'logout' && logoutError.value) {
        // A later roster can confirm the removal after both requests timed out.
        void confirmLogout()
        return
      }
      close()
    }
  },
)

watch(dropped, (list) => {
  if (!list.length) return
  if (dropSource.value === 'drop' && stagePeerId.value && !isSending(stagePeerId.value)) {
    stageOutcome.value = undefined
    stageDirection.value = 'send'
    void send('drop', stagePeerId.value)
    return
  }
  stagePeerId.value = ''
  stageOutcome.value = undefined
  closeSettings()
  close()
})

watch(
  () => props.settingsOpen,
  (open) => {
    if (open) {
      close()
    }
  },
)
</script>

<template>
  <WinDesktopWorkspace
    :mac="mac"
    :logging-out="loggingOut"
    :modal-open="Boolean(req || panel)"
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
    :update-notice="updateNotice"
    :preferred-name="preferredLoginName"
    :dropped="dropped"
    :dropped-size-label="droppedSizeLabel"
    :dropped-preview="droppedPreview"
    :dragging="dragging"
    :update-state="updateState"
    :update-info="updateInfo"
    :update-ready="updateProgress.stage === 'ready'"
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
    :connect-short="connectShort"
    :copy-clipboard="handleCopyClipboard"
    @update:settings-open="emit('update:settingsOpen', $event)"
    @nav-change="(nav) => (activeNav = nav)"
    @refresh="refresh"
    @clear-clipboard-unread="clipboardUnread = 0"
    @open-device="openStage"
    @reorder-device="reorderDevices"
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
    @cancel-item="(id, index) => act('batchCancelItem', { id, index })"
    @stop-batch="(id) => act('batchStop', { id })"
    @retry-batch="(peer) => send('batchRetry', peer)"
    @cancel-job="(id) => act('cancel', { id })"
    @reveal-job="(id) => act('reveal', { id })"
    @copy-job-image="copyJobImage"
    @copy-job-path="copyJobPath"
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
    @open-update="openUpdateModal"
    @open-repo="openRepo"
    @open-inbox="act('inbox')"
    @authorize="panel = 'grant'"
    @request-logout="requestLogout"
    @request-leave-group="panel = 'leaveGroup'"
    @reset-local="act('reset')"
    @notify="notify"
  />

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
    :logging-out="loggingOut"
    :logout-error="logoutError"
    :qr="qr"
    :clock="clock"
    :update-info="updateInfo"
    :update-progress="updateProgress"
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
    @open-update-release="openUpdateRelease"
    @download-update="downloadUpdate"
    @apply-update="applyUpdate"
    @cancel-update="cancelUpdate"
    @notify="notify"
  />
</template>
