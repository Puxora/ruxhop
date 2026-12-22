<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import GuestModals from './components/GuestModals.vue'
import type { StageMode } from './components/TransferStage.vue'
import type { WinNavKey } from './components/win/WinShell.vue'
import WebWorkspace from './components/web/WebWorkspace.vue'
import { useAutoRefresh } from './composables/useAutoRefresh'
import { useDeviceOrder } from './composables/useDeviceOrder'
import { copyImageBlobToClipboard } from './utils/image'
import { sendOutcome } from './utils/sendOutcome'
import { useIncomingBatch } from './composables/useIncomingBatch'
import { useDirectory, type Member } from './web/directory'
import { createDirectFileChannel } from './web/directFile'
import { useWebClipboard } from './web/clipboard'
import { useWebRecords } from './web/records'
import type { BatchInfo, Credentials } from './account'
import { summarizeBatch } from './utils/transfers'
import { useBatch, type BatchRecord } from './web/batch'
import {
  cleanupStaleParts,
  MEMORY_FALLBACK_LIMIT,
  openReceiveSink,
  supportsOpfs,
  type ReceiveSink,
} from './web/storage'
import { getBrowserDeviceName } from './deviceName'
import { preferences } from './preferences'
import { useWebLinks } from './composables/useWebLinks'
import { centerLinkContext } from './composables/useServiceConfig'
import { linkLabel } from './utils/links'
import type { Guest } from './wasm/ruxhop_web'

interface IncomingOffer {
  name: string
  size: number
  key: string
  peerId: string
  sender: string
  batch?: BatchInfo
}

interface ActiveReceive {
  peerId: string
  peerName: string
  name: string
  size: number
  done: number
  phase: string
  batch?: BatchInfo
}

interface StageOutcome {
  mode: Exclude<StageMode, 'idle' | 'active'>
  fileName?: string
  totalBytes?: number
  outcomeCount?: number
  expectedCount?: number
  outcomeKind?: string
  errorCode?: string
  downloadUrl?: string
  canRetry?: boolean
}

const emit = defineEmits<{ 'update:settingsOpen': [value: boolean] }>()

const { t, locale, te } = useI18n()

const opfsReady = supportsOpfs()
const autoReceive = ref(localStorage.getItem(preferences.autoReceive) !== 'false')
const name = ref(getBrowserDeviceName())

type JoinStep = 'guestModule' | 'guestInit' | 'guestLookup' | 'guestConnect' | 'guestApproval'
const joinStep = ref<JoinStep>()
const joinError = ref('')
const guest = shallowRef<Guest>()
const message = ref('')
const code = ref('')
const owner = ref('')
const ownerPeerId = ref('')
const remaining = ref(60)
const input = ref<HTMLInputElement>()
const offer = ref<IncomingOffer>()
const receiving = ref<ActiveReceive>()
const panel = ref('')
const selected = ref<Member>()
const alias = ref('')
const target = ref('')
const activeNav = ref<WinNavKey>('home')
const loggingOut = ref(false)

// Immersive Transfer Stage state
const stageOpen = ref(false)
const stagePeerId = ref('')
const stagePeerName = ref('')
const stagePeerKind = ref('desktop')
const stageDirection = ref<'send' | 'receive'>('send')
const {
  state: incomingBatch,
  start: startIncomingBatch,
  finishItem: finishIncomingBatchItem,
  clear: clearIncomingBatch,
  reset: resetIncomingBatch,
} = useIncomingBatch()
const stageOutcome = ref<StageOutcome>()
const webDragOver = ref(false)

function toggleAutoReceive() {
  autoReceive.value = !autoReceive.value
  localStorage.setItem(preferences.autoReceive, String(autoReceive.value))
}

const {
  records,
  receivedDownloads,
  groupedRecords,
  saveRecord,
  canSaveTogether,
  push: pushRecord,
  remove: removeRecord,
  clear: clearRecordList,
} = useWebRecords()

const saveAll = computed(() => stageOutcome.value?.outcomeKind === 'image' &&
  canSaveTogether(stageOutcome.value.downloadUrl, stageOutcome.value.outcomeCount))

async function saveReceived(url?: string, all = false) {
  try {
    if (await saveRecord(url, all) === 'individual') {
      leaveStage()
      showMessage(t('saveIndividually'))
    }
  } catch {
    error('save')
  }
}

function recordBatchItem(item: BatchRecord) {
  const peerId = item.peer
  const peerName =
    (peerId ? peers.value.find((p) => p.id === peerId)?.name : undefined) ||
    stagePeerName.value ||
    owner.value ||
    undefined
  pushRecord({
    name: item.name,
    peerName,
    size: item.size,
    status: item.status,
    incoming: false,
  })
}

const { batch, batches, busy, send, stop, cancelItem, clear, clearFinished, resetBatches, progress, total, phase: sendPhase, touchProgress } =
  useBatch(() => stagePeerId.value, recordBatchItem)
const background = computed(() => batches.value.find(b => b.running))

const {
  directory,
  endpoint,
  me,
  peers,
  restoring,
  expired,
  resumedAt,
  login,
  registrationPending,
  retryRegistration,
  sync,
  reconnect,
  remove,
  rename,
  logout,
  grant,
  connectionRequest,
  answerConnection,
  updatePool, linkIdentity,
} = useDirectory(handle, reset, error, () => busy.value || !!(receiving.value || offer.value))

const {
  items: clipboardItems,
  unread: clipboardUnread,
  sending: clipboardSending,
  syncing: clipboardSyncing,
  push: pushWebClipboard,
  clear: clearWebClipboard,
  remove: removeWebClipboard,
  copy: copyWebClipboard,
  save: saveWebClipboard,
  sendText: handleSendWebClipboardText,
  sendImage: handleSendWebClipboardImage,
  pull: pullWebClipboard,
} = useWebClipboard({
  getEndpoint: () => guest.value || endpoint.value,
  getTargets: (pull = false) => {
    if (directory.value && !directory.value.disconnected) {
      const onlinePeers = peers.value.filter((p) => p.online)
      return onlinePeers.filter((p) => !pull || p.kind !== 'web').map((p) => p.id)
    }
    return !pull && guest.value && ownerPeerId.value ? [ownerPeerId.value] : []
  },
  getMyName: () => me.value?.name || name.value,
  isOnClipboardPage: () => activeNav.value === 'clipboard',
  isBusy: () => busy.value || Boolean(receiving.value || offer.value),
  reconnect,
  t,
  notify: showMessage,
  onError: error,
})

const localDevice = computed(() =>
  me.value ?? (guest.value ? { id: guest.value.id, name: name.value.trim() } : undefined),
)
const connected = computed(() => Boolean(localDevice.value))

const orderedPeers = useDeviceOrder(
  () => peers.value,
  () => {
    const center = directory.value
    if (center && !center.temporary) return ['center', center.url, center.account]
  },
)

const links = useWebLinks(() => guest.value || endpoint.value,
  () => guest.value ? [ownerPeerId.value] : peers.value.map(p => p.id))
const stageLink = computed(() => links.value[stagePeerId.value || ownerPeerId.value])
const filePaths = ref<Record<string, Partial<Record<'send' | 'receive', boolean>>>>({})
const stagePeerOnline = computed(() => {
  if (stageLink.value) return true
  if (guest.value) return true
  if (directory.value?.disconnected) return false
  return Boolean(peers.value.find((p) => p.id === stagePeerId.value)?.online)
})

const stagePeerMeta = computed(() => {
  const path = filePaths.value[stagePeerId.value || ownerPeerId.value]?.[stageDirection.value]
  if (path === true) return t('webFileDirect')
  if (path === false && stageLink.value?.route !== 'relay') return t('relayActive')
  if (stageLink.value) return linkLabel(stageLink.value, t, centerLinkContext(directory.value))
  if (guest.value) return t('until', { n: remaining.value })
  if (directory.value?.disconnected) return t('unknownPresence')
  if (receiving.value?.peerId === stagePeerId.value || batch.value?.running) return t('detecting')
  return t(stagePeerOnline.value ? 'online' : 'offline')
})

const activeSendItem = computed(() => batch.value?.items.find((i) => i.status === 'sending'))
const stageBatchMeta = computed(() => {
  if (stageDirection.value === 'receive') {
    const rec = receiving.value
    const info = rec?.batch
    if (info && info.count > 1) {
      const totalBytes = Math.max(info.totalBytes, info.offsetBytes + (rec?.size || 0))
      const doneBytes = Math.min(totalBytes, info.offsetBytes + (rec?.done || 0))
      return { id: info.id, index: info.index, count: info.count, kind: info.kind, doneBytes, totalBytes }
    }
    const pending = incomingBatch.value
    if (pending && pending.count > 1) {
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
  const b = batch.value
  if (!b) return { id: undefined, index: 1, count: 1, kind: undefined, doneBytes: 0, totalBytes: 0 }
  return summarizeBatch(b, [])
})

const stagePhase = computed(() =>
  stageDirection.value === 'receive'
    ? receiving.value?.phase || (incomingBatch.value?.waitingNext ? 'receiving' : undefined)
    : sendPhase.value,
)
const stageFileName = computed(() =>
  stageDirection.value === 'receive'
    ? receiving.value?.name ||
      (incomingBatch.value?.waitingNext ? incomingBatch.value.lastFileName : undefined) ||
      stageOutcome.value?.fileName
    : activeSendItem.value?.name || stageOutcome.value?.fileName,
)
const stageTotalBytes = computed(() =>
  stageDirection.value === 'receive'
    ? receiving.value?.size || stageOutcome.value?.totalBytes
    : total.value || stageOutcome.value?.totalBytes,
)

const stageMode = computed<StageMode>(() => {
  if (stageDirection.value === 'receive' && (receiving.value || incomingBatch.value?.waitingNext)) {
    return 'active'
  }
  if (stageDirection.value === 'send' && batch.value?.running) {
    return 'active'
  }
  if (stageOutcome.value) return stageOutcome.value.mode
  return 'idle'
})

// Background mini-pill when user minimized an active transfer
const miniTransfer = computed(() => {
  if (stageOpen.value) return undefined
  if (receiving.value) {
    return {
      label: receiving.value.name,
      percent: Math.min(100, Math.round((receiving.value.done / (receiving.value.size || 1)) * 100)),
    }
  }
  const group = background.value
  if (group) return {
    label: group.items.find(i => i.status === 'sending')?.name || t('status.packing'),
    percent: summarizeBatch(group, []).percent,
  }
  return undefined
})

useAutoRefresh(
  () => Boolean(directory.value && me.value) && activeNav.value === 'devices' && !stageOpen.value,
  () => {
    void sync()
  },
  activeNav,
)

function handleNavChange(nav: WinNavKey) {
  activeNav.value = nav
  if (nav === 'clipboard') {
    clipboardUnread.value = 0
    void pullWebClipboard({ allowHeal: true })
  }
}

watch(
  () => peers.value.filter((p) => p.online && p.kind !== 'web').map((p) => p.id).join(','),
  (ids) => {
    if (connected.value && ids) void pullWebClipboard({ allowHeal: false })
  },
)

watch(resumedAt, (ts) => {
  if (ts > 0 && connected.value) {
    void pullWebClipboard({ manual: true, allowHeal: true })
  }
})

const fmt = (secs: number) =>
  new Date(secs * 1000).toLocaleString(locale.value, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })

function openRepo() {
  window.open(__REPO_URL__, '_blank', 'noopener,noreferrer')
}

function closeSettings() {
  emit('update:settingsOpen', false)
}

function openEditPeer(peer: Member) {
  selected.value = peer
  alias.value = peer.name
  panel.value = 'edit'
}

function openStageForPeer(id: string, peerName: string, kind: string) {
  closeSettings()
  stagePeerId.value = id
  stagePeerName.value = peerName
  stagePeerKind.value = kind
  stageDirection.value = !batch.value?.running && receiving.value?.peerId === id ? 'receive' : 'send'
  stageOutcome.value = stageDirection.value === 'send' && batch.value && !batch.value.running
    ? sendOutcome(batch.value) : undefined
  stageOpen.value = true
}

function openMiniStage() {
  if (receiving.value) {
    const matched = peers.value.find((p) => p.id === receiving.value!.peerId)
    stagePeerId.value = receiving.value.peerId
    stagePeerName.value = receiving.value.peerName || matched?.name || owner.value
    stagePeerKind.value = matched?.kind || 'desktop'
    stageDirection.value = 'receive'
    stageOutcome.value = undefined
    stageOpen.value = true
  } else if (background.value) {
    const id = background.value.peer
    const matched = peers.value.find(p => p.id === id)
    openStageForPeer(id, matched?.name || owner.value, matched?.kind || 'desktop')
  }
}

function leaveStage() {
  clearIncomingBatch()
  stageOpen.value = false
  stageOutcome.value = undefined
}

function resetStage() {
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  if (batch.value && !batch.value.running) {
    clear()
  }
}

function triggerFilePick() {
  if (batch.value?.running || expired.value) return
  clearIncomingBatch()
  target.value = stagePeerId.value
  input.value?.click()
}

function handleStageDrop(event: DragEvent) {
  webDragOver.value = false
  if (batch.value?.running || expired.value) return
  const files = Array.from(event.dataTransfer?.files || [])
  const ep = guest.value || endpoint.value
  if (!ep || !files.length) return
  clearIncomingBatch()
  stageOutcome.value = undefined
  stageDirection.value = 'send'
  void runSend(ep, stagePeerId.value, files)
}

function stageCancel() {
  clearIncomingBatch()
  if (stageDirection.value === 'receive' && receiving.value) {
    cancelReceive()
  } else if (batch.value?.running) {
    stop()
  }
}

watch(
  () => directory.value?.account,
  () => {
    panel.value = ''
    stageOpen.value = false
    if (directory.value && new URLSearchParams(location.search).get('login') === 'link')
      emit('update:settingsOpen', true)
    else closeSettings()
  },
)

let clock = 0
let notice = 0
let resolveOffer: ((sink: ReceiveSink | false) => void) | undefined

function showMessage(text: string) {
  message.value = text
  clearTimeout(notice)
  notice = window.setTimeout(() => (message.value = ''), 3600)
}

function clearRecords() {
  clearFinished()
  clearRecordList()
  panel.value = ''
}

function reset() {
  void answer(false)
  resetIncomingBatch()
  receiving.value = undefined
  filePaths.value = {}
  stageOpen.value = false
  stageOutcome.value = undefined
  panel.value = ''
  resetBatches()
  clearRecords()
  clearWebClipboard()
}

async function signIn(data: Credentials) {
  await login(data)
  message.value = ''
}

async function connectWithCode(value: string) {
  let ticket: string | undefined
  try {
    ticket = await login({
      op: 'connect', url: location.origin, code: value,
      name: name.value.trim() || t('defaultName'), remember: true,
    }, verification => {
      code.value = verification
      joinStep.value = 'guestApproval'
    })
  } finally {
    joinStep.value = undefined
    code.value = ''
  }
  if (ticket) {
    await joinWithTicket(ticket)
    return Boolean(guest.value)
  }
  return Boolean(directory.value)
}

async function retrySignIn() {
  await retryRegistration()
  message.value = ''
}

async function edit(forget: boolean) {
  try {
    if (!selected.value) return
    if (forget) await remove(selected.value.id)
    else await rename(alias.value.trim(), selected.value.id)
    panel.value = ''
  } catch (e) {
    error(e)
  }
}

async function acceptIntoSink(incoming: IncomingOffer): Promise<ReceiveSink | false> {
  const matched = peers.value.find((p) => p.id === incoming.peerId)
  try {
    const sink = await openReceiveSink(incoming.key, incoming.size, (completed) => {
      pushRecord({
        name: incoming.name,
        peerName: incoming.sender || matched?.name || owner.value || undefined,
        size: incoming.size,
        status: 'done',
        incoming: true,
        url: completed.url,
        blob: completed.blob,
        group: incoming.batch && JSON.stringify([incoming.peerId, incoming.batch.id]),
        index: incoming.batch?.index,
        cleanup: completed.cleanup,
      })
      const visible = () => stageOpen.value && stageDirection.value === 'receive' &&
        stagePeerId.value === incoming.peerId
      const result = finishIncomingBatchItem(
        { ...incoming, fileName: incoming.name, downloadUrl: completed.url },
        (summary) => {
          if (visible()) stageOutcome.value = { mode: 'done', ...summary }
        },
      )
      if (!visible()) return
      if (result) stageOutcome.value = { mode: 'done', ...result }
      else if (!incoming.batch || incoming.batch.count <= 1) {
        stageOutcome.value = {
          mode: 'done', fileName: incoming.name, totalBytes: incoming.size, downloadUrl: completed.url,
        }
      }
    })
    receiving.value = { ...incoming, peerName: incoming.sender || matched?.name || owner.value, done: 0, phase: 'receiving' }
    if (stageOpen.value && (stagePeerId.value !== incoming.peerId || stageDirection.value === 'send')) return sink
    closeSettings()
    startIncomingBatch(incoming.peerId, incoming.name, incoming.batch)
    stagePeerId.value = incoming.peerId
    stagePeerName.value = incoming.sender || matched?.name || owner.value
    stagePeerKind.value = matched?.kind || 'desktop'
    stageDirection.value = 'receive'
    stageOutcome.value = undefined
    stageOpen.value = true
    return sink
  } catch (e) {
    error(e)
    return false
  }
}

async function answer(yes: boolean) {
  const resolver = resolveOffer
  const current = offer.value
  resolveOffer = undefined
  offer.value = undefined
  if (!resolver) return
  if (!yes || !current) {
    resolver(false)
    return
  }
  resolver(await acceptIntoSink(current))
}

function cancelReceive() {
  const ep = guest.value || endpoint.value
  ep?.cancel_receive()
}

function handle(raw: string, bytes?: Uint8Array) {
  const e = JSON.parse(raw)
  switch (e.type) {
    case 'directFile':
      return directory.value && peers.value.some((peer) => peer.id === e.peer && peer.kind === 'web')
        ? createDirectFileChannel(e.offer, e.receiveWindow, e.frameSize)
        : null
    case 'filePath': {
      const path = filePaths.value[e.peer] ??= {}
      path[e.incoming ? 'receive' : 'send'] = e.direct === true
      break
    }
    case 'clipboard': {
      const senderName = peers.value.find((m) => m.id === e.peer)?.name || owner.value
      const kind = e.kind === 'image/png' ? 'image/png' : 'text/plain'
      const blob =
        kind === 'image/png' && bytes?.byteLength
          ? new Blob([bytes.slice()], { type: 'image/png' })
          : undefined
      const imageUrl = blob ? URL.createObjectURL(blob) : undefined
      pushWebClipboard({
        id: e.id || `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        peerName: senderName,
        incoming: true,
        kind,
        text: kind === 'text/plain' ? e.text : undefined,
        imageUrl,
        blob,
        hash: e.hash,
        size: Number(e.size || 0),
        time: Number(e.time || Math.floor(Date.now() / 1000)),
      })
      break
    }
    case 'lookup':
      joinStep.value = 'guestLookup'
      break
    case 'connecting':
      joinStep.value = 'guestConnect'
      break
    case 'code':
      joinStep.value = 'guestApproval'
      code.value = e.code
      break
    case 'paired':
      owner.value = e.owner.name
      ownerPeerId.value = e.owner.id || ''
      break
    case 'progress':
      touchProgress(e.key, e.done, e.phase)
      break
    case 'offer': {
      const memoryBytes = receivedDownloads.value.reduce((n, d) => n + d.size, 0)
      if (
        offer.value ||
        receivedDownloads.value.length >= 100 ||
        (!opfsReady && memoryBytes + e.file.size > 3 * MEMORY_FALLBACK_LIMIT)
      ) {
        error('downloadsFull')
        return false
      }
      if (!opfsReady && e.file.size > MEMORY_FALLBACK_LIMIT) {
        error('limit')
        return false
      }
      const incoming: IncomingOffer = {
        name: e.file.name,
        size: e.file.size,
        key: e.key,
        peerId: e.peer || '',
        sender: peers.value.find((m) => m.id === e.peer)?.name || owner.value,
        batch: e.file.batch,
      }
      delete filePaths.value[incoming.peerId]?.receive
      if (autoReceive.value && directory.value) {
        return acceptIntoSink(incoming)
      }
      offer.value = incoming
      return new Promise<ReceiveSink | false>((resolve) => {
        resolveOffer = resolve
        window.setTimeout(() => {
          if (resolveOffer === resolve) void answer(false)
        }, 95000)
      })
    }
    case 'recvProgress':
      receiving.value = {
        peerId: receiving.value?.peerId || '',
        peerName: receiving.value?.peerName || owner.value,
        name: e.name,
        size: e.size,
        done: e.done,
        phase: e.phase,
        batch: e.batch,
      }
      break
    case 'recvDone':
      receiving.value = undefined
      break
    case 'recvEnded':
      clearIncomingBatch()
      if (receiving.value) {
        const status = e.status === 'cancelled' ? 'cancelled' : 'failed'
        pushRecord({
          name: receiving.value.name,
          peerName: receiving.value.peerName || owner.value || undefined,
          size: receiving.value.size,
          status,
          incoming: true,
        })
        if (stageOpen.value && stageDirection.value === 'receive') {
          const saved = finishIncomingBatchItem(
            { ...receiving.value, fileName: receiving.value.name }, () => {}, false,
          )
          stageOutcome.value = saved ? { mode: 'done', ...saved } :
            { mode: status, fileName: receiving.value.name, errorCode: status }
        }
      }
      receiving.value = undefined
      break
    case 'withdrawn':
      void answer(false)
      break
    case 'failed':
      void answer(false)
      if (receiving.value && stageOpen.value && stageDirection.value === 'receive') {
        stageOutcome.value = {
          mode: 'failed',
          fileName: receiving.value.name,
          errorCode: e.error || 'failed',
        }
      }
      receiving.value = undefined
      if (!stageOpen.value) error(e.error || 'failed')
  }
}

function error(e: unknown) {
  showMessage(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
}

function reload() {
  window.location.reload()
}

function disconnect() {
  clearInterval(clock)
  reset()
  void guest.value?.close()
  guest.value = undefined
  code.value = ''
  owner.value = ''
  ownerPeerId.value = ''
}

async function joinWithTicket(ticket: string) {
  if (joinStep.value || guest.value) return
  message.value = ''
  joinError.value = ''
  joinStep.value = 'guestModule'
  try {
    const api = await import('./wasm/ruxhop_web')
    await api.default()
    joinStep.value = 'guestInit'
    guest.value = await api.join(ticket.trim(), name.value.trim(), handle)
    remaining.value = 60
    const end = Date.now() + 3600000
    clock = window.setInterval(() => {
      remaining.value = Math.ceil((end - Date.now()) / 60000)
      if (remaining.value <= 0) disconnect()
    }, 3000)
  } catch (e) {
    const key =
      typeof e === 'string' && ['invite', 'name', 'denied'].includes(e) ? e : joinStep.value
    joinError.value = 'error.' + key
  } finally {
    joinStep.value = undefined
    code.value = ''
  }
}

async function runSend(ep: Guest, peerId: string, files?: File[]) {
  message.value = ''
  if (stagePeerId.value === peerId) stageOutcome.value = undefined
  delete filePaths.value[peerId]?.send
  try {
    const web = peers.value.find(p => p.id === peerId)?.kind === 'web'
    await send(ep, peerId, files, web ? 1 : 2)
  } catch (e) {
    error(e)
    return
  }
  const b = batch.value
  if (!b || b.running) return
  if (stageDirection.value === 'send' && stagePeerId.value === peerId) {
    stageOutcome.value = sendOutcome(b)
  }
}

async function pick() {
  const files = Array.from(input.value?.files || [])
  if (input.value) input.value.value = ''
  const ep = guest.value || endpoint.value
  if (!ep || !files.length) return
  await runSend(ep, target.value, files)
}

async function retry(peer = stagePeerId.value) {
  const ep = guest.value || endpoint.value
  if (ep) await runSend(ep, peer)
}

function reorderPeers(fromId: string, toId: string) {
  orderedPeers.move(fromId, toId)
}

async function copyRecordImage(id: string) {
  const rec = records.value.find((item) => item.id === id)
  if (!rec?.blob) {
    error('missing')
    return
  }
  try {
    await copyImageBlobToClipboard(rec.blob)
    showMessage(t('imageCopied'))
  } catch (e) {
    const code = e instanceof Error ? e.message : 'copyFailed'
    if (code === 'limit' || code === 'file') {
      error(code)
    } else {
      showMessage(t('copyFailed'))
    }
  }
}

function closeModal() {
  if (panel.value === 'logout' && loggingOut.value) return
  panel.value = ''
}

async function confirmLogout() {
  if (loggingOut.value) return
  loggingOut.value = true
  try {
    await logout()
    panel.value = ''
    closeSettings()
  } catch (e) {
    if (e === 'centerTimeout' || e === 'centerOffline') showMessage(t('signOutUnconfirmed'))
    else error(e)
  } finally {
    loggingOut.value = false
  }
}

const modalTitle = computed(() => {
  if (offer.value) return `${offer.value.sender} · ${t('incoming')}`
  if (panel.value === 'grant') return t('authorize')
  if (panel.value === 'edit') return t('manage')
  if (panel.value === 'remove') return t('remove')
  if (panel.value === 'clear') return t('clear')
  if (panel.value === 'logout') return t('signOut')
  return ''
})

onMounted(() => {
  void cleanupStaleParts()
})

onUnmounted(() => {
  clearIncomingBatch()
  clearTimeout(notice)
  disconnect()
})
</script>

<template>
  <input hidden ref="input" type="file" multiple @change="pick" />

  <WebWorkspace
    :restoring="restoring"
    :join-step="joinStep"
    :join-code="code"
    :join-error="joinError"
    :directory="directory"
    :expired="expired"
    :local-device="localDevice"
    :device-name="name"
    :peers="orderedPeers"
    :links="links"
    :guest-owner="guest ? owner : undefined"
    :guest-remaining="remaining"
    :received-downloads="receivedDownloads"
    :records="records"
    :grouped-records="groupedRecords"
    :receiving="receiving"
    :clipboard-items="clipboardItems"
    :clipboard-unread="clipboardUnread"
    :clipboard-sending="clipboardSending"
    :clipboard-syncing="clipboardSyncing"
    :auto-receive="autoReceive"
    :busy="busy"
    :message="message"
    :stage-open="connected && stageOpen"
    :stage-peer-id="stagePeerId"
    :stage-peer-name="stagePeerName"
    :stage-peer-kind="stagePeerKind"
    :stage-peer-meta="stagePeerMeta"
    :stage-peer-online="stagePeerOnline"
    :stage-mode="stageMode"
    :stage-direction="stageDirection"
    :stage-phase="stagePhase"
    :stage-file-name="stageFileName"
    :stage-done-bytes="stageDirection === 'receive' ? receiving?.done : progress"
    :stage-total-bytes="stageTotalBytes"
    :stage-batch-meta="stageBatchMeta"
    :stage-outcome="stageOutcome"
    :save-all="saveAll"
    :drag-active="webDragOver"
    :mini-transfer="miniTransfer"
    :format-time="fmt"
    :issue-grant="grant"
    :connect-with-code="connectWithCode"
    :sign-in="signIn"
    :retry-registration="registrationPending ? retrySignIn : undefined"
    :link-identity="linkIdentity"
    :update-pool="updatePool"
    :rename="rename"
    :logout="logout"
    :join-guest-with-code="joinWithTicket"
    :copy-clipboard="copyWebClipboard"
    @nav-change="handleNavChange"
    @clear-clipboard-unread="clipboardUnread = 0"
    @dismiss-toast="message = ''"
    @cancel-join="reload"
    @sync="sync"
    @open-peer="openStageForPeer"
    @reorder-peer="reorderPeers"
    @leave-stage="leaveStage"
    @pick-files="triggerFilePick"
    :batches="batches"
    @cancel-item="cancelItem"
    @stop-batch="stop"
    @retry-batch="retry"
    @cancel-transfer="stageCancel"
    @retry-transfer="retry"
    @save-received="(url, all) => saveReceived(url, all)"
    @reset-transfer="resetStage"
    @open-mini-transfer="openMiniStage"
    @drag-over="webDragOver = true"
    @drag-leave="webDragOver = false"
    @drop-files="handleStageDrop"
    @edit-peer="openEditPeer"
    @disconnect-guest="disconnect"
    @send-clipboard-text="handleSendWebClipboardText"
    @send-clipboard-image="handleSendWebClipboardImage"
    @save-clipboard="saveWebClipboard"
    @remove-clipboard="removeWebClipboard"
    @clear-clipboard="clearWebClipboard"
    @refresh-clipboard="pullWebClipboard({ manual: true, allowHeal: true })"
    @clipboard-error="error"
    @cancel-receive="cancelReceive"
    @copy-record-image="copyRecordImage"
    @remove-record="removeRecord"
    @request-clear-history="panel = 'clear'"
    @toggle-auto-receive="toggleAutoReceive"
    @open-repo="openRepo"
    @authorize="panel = 'grant'"
    @request-logout="panel = 'logout'"
    @notify="showMessage"
  />

  <GuestModals
    v-model:panel="panel"
    v-model:alias="alias"
    :modal-title="modalTitle"
    :offer="offer"
    :directory="directory"
    :me="me"
    :selected="selected"
    :links="links"
    :busy="busy"
    :logging-out="loggingOut"
    :grant="grant"
    :connection-request="connectionRequest"
    :rename="rename"
    :logout="logout"
    @close="closeModal"
    @answer="answer"
    @answer-connection="(yes) => answerConnection(yes).catch(error)"
    @edit="edit"
    @clear-records="clearRecords"
    @confirm-logout="confirmLogout"
    @notify="showMessage"
  />
</template>
