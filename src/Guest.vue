<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted, computed, watch, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Globe2,
  QrCode,
  LockKeyhole,
  X,
  Ellipsis,
  Monitor,
  Clipboard,
  CloudOff,
  Laptop,
  Smartphone,
  RefreshCw,
  History,
  Trash2,
  Plus,
} from 'lucide-vue-next'
import Artwork from './Artwork.vue'
import Scanner from './Scanner.vue'
import AccountPanel from './AccountPanel.vue'
import CenterLogin from './CenterLogin.vue'
import AppTooltip from './components/AppTooltip.vue'
import ClipboardPanel from './components/ClipboardPanel.vue'
import DeviceIdChip from './components/DeviceIdChip.vue'
import ModalSheet from './components/ModalSheet.vue'
import TabBar, { type TabItem } from './components/TabBar.vue'
import TransferCard from './components/TransferCard.vue'
import TransferStage, { type StageMode } from './components/TransferStage.vue'
import DesktopSettings from './components/DesktopSettings.vue'
import { useChrome } from './chrome'
import { sendOutcome } from './utils/sendOutcome'
import { useIncomingBatch } from './composables/useIncomingBatch'
import { useDirectory, type Member } from './web/directory'
import { useWebClipboard } from './web/clipboard'
import { useWebRecords } from './web/records'
import { GRANT_PREFIX, type BatchInfo, type Credentials } from './account'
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
import ConnectionDetails from './components/ConnectionDetails.vue'
import { useWebLinks } from './composables/useWebLinks'
import { linkLabel } from './utils/links'
import { size } from './i18n'
import { formatHistoryTime, type DateGroupKey } from './utils/format'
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

const props = defineProps<{ settingsOpen?: boolean }>()
const emit = defineEmits<{ 'update:settingsOpen': [value: boolean] }>()

const { t, locale, te } = useI18n()
const { setSubpage } = useChrome()

const opfsReady = supportsOpfs()
const autoReceive = ref(localStorage.getItem(preferences.autoReceive) !== 'false')
const invitation = ref('')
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
const scanning = ref(false)
const offer = ref<IncomingOffer>()
const receiving = ref<ActiveReceive>()
const signing = ref(new URLSearchParams(location.search).get('login') === 'web')
const panel = ref('')
const selected = ref<Member>()
const alias = ref('')
const target = ref('')
const grantText = ref('')
const page = ref<'home' | 'clipboard' | 'history'>('home')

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

const dateGroupLabels: Record<DateGroupKey, string> = {
  today: 'dateToday',
  yesterday: 'dateYesterday',
  earlier: 'dateEarlier',
}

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
      page.value = 'history'
      showMessage(t('saveIndividually'))
    }
  } catch {
    error('save')
  }
}

function recordBatchItem(item: BatchRecord) {
  pushRecord({
    name: item.name,
    size: item.size,
    status: item.status,
    incoming: false,
  })
}

const { batch, send, stop, clear, progress, total, phase: sendPhase, touchProgress } =
  useBatch(recordBatchItem)
const busy = computed(() => !!batch.value?.running)

const {
  directory,
  endpoint,
  me,
  peers,
  restoring,
  expired,
  resumedAt,
  login,
  sync,
  reconnect,
  remove,
  rename,
  logout,
  grant,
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
  isOnClipboardPage: () => page.value === 'clipboard',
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

const sortedPeers = computed(() => {
  const list = [...peers.value]
  return list.sort((a, b) => Number(b.online) - Number(a.online))
})

const links = useWebLinks(() => guest.value || endpoint.value,
  () => guest.value ? [ownerPeerId.value] : peers.value.map(p => p.id))
const stageLink = computed(() => links.value[stagePeerId.value || ownerPeerId.value])
const stagePeerOnline = computed(() => {
  if (stageLink.value) return true
  if (guest.value) return true
  if (directory.value?.disconnected) return false
  return Boolean(peers.value.find((p) => p.id === stagePeerId.value)?.online)
})

const stagePeerMeta = computed(() => {
  if (stageLink.value) return linkLabel(stageLink.value, t)
  if (guest.value) return t('until', { n: remaining.value })
  if (directory.value?.disconnected) return t('unknownPresence')
  if (receiving.value || busy.value) return t('detecting')
  return t(stagePeerOnline.value ? 'online' : 'offline')
})

const tabItems = computed<TabItem[]>(() => [
  { key: 'home', label: t('tabDevices'), icon: Monitor },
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
    badge: (receiving.value ? 1 : 0) || undefined,
  },
])

const footerHintKey = computed(() => {
  if (directory.value) return opfsReady ? 'accountLimit' : 'accountLimitFallback'
  return opfsReady ? 'webLimit' : 'webLimitFallback'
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
  const count = b.items.length
  const sendingIdx = b.items.findIndex((i) => i.status === 'sending')
  const doneCount = b.items.filter((i) => !['queued', 'sending'].includes(i.status)).length
  const activeDone = sendPhase.value === 'sending' || sendPhase.value === 'verifying' ? progress.value : 0
  const totalBytes = Math.max(b.totalBytes || 0, (b.doneBytes || 0) + total.value)
  return {
    id: b.id,
    index: sendingIdx >= 0 ? sendingIdx + 1 : Math.min(doneCount + 1, count),
    count,
    kind: b.kind,
    doneBytes: Math.min(totalBytes, (b.doneBytes || 0) + activeDone),
    totalBytes,
  }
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
  if (stageDirection.value === 'send' && busy.value && batch.value?.peer === stagePeerId.value) {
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
      incoming: true,
      name: receiving.value.name,
      status: receiving.value.phase,
      pct: Math.min(100, Math.round((receiving.value.done / (receiving.value.size || 1)) * 100)),
    }
  }
  if (busy.value) {
    return {
      incoming: false,
      name: activeSendItem.value?.name || t('status.packing'),
      status: sendPhase.value,
      pct: Math.min(100, Math.round((progress.value / (total.value || 1)) * 100)),
    }
  }
  return undefined
})

// Synchronize unified TitleBar subpage chrome
watchEffect(() => {
  if (signing.value) {
    setSubpage({
      backLabel: t('back'),
      hideSettings: true,
      onBack: () => {
        signing.value = false
        grantText.value = ''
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
  if (connected.value && stageOpen.value) {
    setSubpage({
      backLabel: t('back'),
      hideSettings: true,
      onBack: leaveStage,
    })
    return
  }
  setSubpage(null)
})

function switchPage(key: string) {
  if (key === 'home' || key === 'clipboard' || key === 'history') {
    page.value = key
    if (key === 'clipboard') {
      clipboardUnread.value = 0
      void pullWebClipboard({ allowHeal: true })
    }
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

function peerIcon(kind: string) {
  if (kind === 'phone') return Smartphone
  if (kind === 'web') return Globe2
  if (kind === 'laptop') return Laptop
  return Monitor
}

function openStageForPeer(id: string, peerName: string, kind: string) {
  closeSettings()
  stagePeerId.value = id
  stagePeerName.value = peerName
  stagePeerKind.value = kind
  stageDirection.value = receiving.value?.peerId === id ? 'receive' : 'send'
  stageOutcome.value = undefined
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
  } else if (busy.value && batch.value) {
    const matched = peers.value.find((p) => p.id === batch.value!.peer)
    stagePeerId.value = batch.value.peer
    stagePeerName.value = matched?.name || owner.value
    stagePeerKind.value = matched?.kind || 'desktop'
    stageDirection.value = 'send'
    stageOutcome.value = undefined
    stageOpen.value = true
  }
}

function leaveStage() {
  clearIncomingBatch()
  stageOpen.value = false
  stageOutcome.value = undefined
  if (batch.value && !batch.value.running) {
    clear()
  }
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
  if (busy.value || expired.value) return
  clearIncomingBatch()
  target.value = stagePeerId.value
  input.value?.click()
}

function handleStageDrop(event: DragEvent) {
  webDragOver.value = false
  if (busy.value || expired.value) return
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
  } else if (busy.value) {
    stop()
  }
}

watch(
  () => directory.value?.account,
  () => {
    panel.value = ''
    page.value = 'home'
    stageOpen.value = false
    if (directory.value) signing.value = false
    if (directory.value && new URLSearchParams(location.search).get('login') === 'link')
      emit('update:settingsOpen', true)
    else closeSettings()
  },
)

watch(
  () => props.settingsOpen,
  (open) => {
    if (open) signing.value = false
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
  clearRecordList()
  panel.value = ''
}

function reset() {
  void answer(false)
  resetIncomingBatch()
  receiving.value = undefined
  stageOpen.value = false
  stageOutcome.value = undefined
  panel.value = ''
  clear()
  clearRecords()
  clearWebClipboard()
  page.value = 'home'
}

function scanned(value: string) {
  scanning.value = false
  if (value.startsWith(GRANT_PREFIX)) {
    grantText.value = value
    signing.value = true
  } else invitation.value = value
}

async function signIn(data: Credentials) {
  await login(data)
  signing.value = false
  message.value = grantText.value = invitation.value = ''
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
      touchProgress(e.done, e.phase, e.size)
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
        peerId: stagePeerId.value,
        peerName: stagePeerName.value || owner.value,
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

function stopScan() {
  scanning.value = false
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

async function join() {
  if (joinStep.value || guest.value) return
  if (invitation.value.trim().startsWith(GRANT_PREFIX))
    return scanned(invitation.value.trim())
  message.value = ''
  joinError.value = ''
  joinStep.value = 'guestModule'
  stopScan()
  try {
    const api = await import('./wasm/ruxhop_web')
    await api.default()
    joinStep.value = 'guestInit'
    guest.value = await api.join(invitation.value.trim(), name.value.trim(), handle)
    invitation.value = ''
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
  stageOutcome.value = undefined
  try {
    await send(ep, peerId, files)
  } catch (e) {
    error(e)
    return
  }
  const b = batch.value
  if (!b) return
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

async function retry() {
  const ep = guest.value || endpoint.value
  if (ep && batch.value) await runSend(ep, batch.value.peer)
}

const modalTitle = computed(() => {
  if (offer.value) return `${offer.value.sender} · ${t('incoming')}`
  if (panel.value === 'grant') return t('authorize')
  if (panel.value === 'edit') return t('manage')
  if (panel.value === 'remove') return t('remove')
  if (panel.value === 'clear') return t('clear')
  return ''
})

onMounted(() => {
  void cleanupStaleParts()
})

onUnmounted(() => {
  clearIncomingBatch()
  setSubpage(null)
  clearTimeout(notice)
  disconnect()
})
</script>

<template>
  <input hidden ref="input" type="file" multiple @change="pick" />

  <div v-if="restoring && !directory" class="centered-view">
    <div class="centered-card is-text-center">
      <p class="info-sub">{{ t('loading') }}</p>
    </div>
  </div>

  <CenterLogin
    v-else-if="signing && !directory"
    hide-back
    :initial-name="name"
    :initial-code="grantText"
    :submit="signIn"
    @back="
      () => {
        signing = false
        grantText = ''
      }
    "
  />

  <section v-else-if="settingsOpen" class="scroll-area">
    <DesktopSettings
      :center="directory"
      :update-pool="updatePool"
      :link-identity="linkIdentity"
      :me="me?.name"
      :id="me?.id"
      :auto-all="autoReceive"
      :busy="busy"
      :issue="grant"
      :rename="rename"
      :logout="logout"
      @toggle-auto-all="toggleAutoReceive"
      @open-repo="openRepo"
    />
  </section>

  <!-- Immersive Single-Device Transfer Stage -->
  <div
    v-else-if="connected && stageOpen"
    class="stage-drop-shell"
    @dragover.prevent="webDragOver = true"
    @dragleave.self="webDragOver = false"
    @drop.prevent="handleStageDrop"
  >
    <TransferStage
      :peer-name="stagePeerName || owner"
      :peer-kind="stagePeerKind"
      :peer-meta="stagePeerMeta"
      :peer-online="stagePeerOnline"
      :mode="stageMode"
      :incoming="stageDirection === 'receive'"
      :phase="stagePhase"
      :file-name="stageFileName"
      :done-bytes="stageDirection === 'receive' ? receiving?.done : progress"
      :total-bytes="stageTotalBytes"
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
      :download-url="stageOutcome?.downloadUrl"
      :save-all="saveAll"
      @save="saveReceived(stageOutcome?.downloadUrl, saveAll)"
      :can-retry="stageOutcome?.canRetry"
      :drag-active="webDragOver"
      @back="leaveStage"
      @pick-files="triggerFilePick"
      @cancel="stageCancel"
      @retry="retry"
      @reset="resetStage"
    />
  </div>

  <template v-else-if="localDevice">
    <TabBar
      :model-value="page"
      :tabs="tabItems"
      :label="t('title')"
      @update:model-value="switchPage"
    />

    <div v-if="page === 'home' && directory && me" class="page-toolbar">
      <span class="page-toolbar-title">
        <template v-if="sortedPeers.length">{{ t('deviceCount', { n: sortedPeers.length }) }}</template>
      </span>
      <div class="page-toolbar-actions">
        <AppTooltip :content="t('refresh')">
          <button type="button" class="icon-btn" :aria-label="t('refresh')" @click="sync">
            <RefreshCw />
          </button>
        </AppTooltip>
        <AppTooltip v-if="!directory.temporary && sortedPeers.length" :content="t('authorize')">
          <button
            type="button"
            class="icon-btn is-soft"
            :aria-label="t('authorize')"
            @click="panel = 'grant'"
          >
            <Plus />
          </button>
        </AppTooltip>
      </div>
    </div>

    <div v-else-if="page === 'clipboard'" class="page-toolbar">
      <span class="page-toolbar-title">
        <template v-if="clipboardItems.length">
          {{ t('clipboardCount', { n: clipboardItems.length }) }}
        </template>
      </span>
      <div class="page-toolbar-actions">
        <AppTooltip :content="t('refresh')">
          <button
            type="button"
            class="icon-btn"
            :disabled="clipboardSyncing"
            :aria-label="t('refresh')"
            @click="pullWebClipboard({ manual: true, allowHeal: true })"
          >
            <RefreshCw :class="{ 'is-spinning': clipboardSyncing }" />
          </button>
        </AppTooltip>
        <button
          v-if="clipboardItems.length"
          type="button"
          class="toolbar-text-btn is-danger"
          @click="clearWebClipboard"
        >
          <Trash2 />
          <span>{{ t('clear') }}</span>
        </button>
      </div>
    </div>

    <div v-else-if="page === 'history' && records.length" class="page-toolbar">
      <span class="page-toolbar-title">
        {{ t('recordCount', { n: records.length }) }}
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
        <template v-if="directory && me">
          <div v-if="directory.temporary" class="banner is-warn">
            <span>{{ t('temporaryMode') }}</span>
          </div>

          <button
            v-if="!restoring && (directory.disconnected || expired)"
            type="button"
            class="banner is-notice"
            :class="{ 'is-expired': expired }"
            @click="sync"
          >
            <span class="notice-icon" aria-hidden="true">
              <CloudOff />
            </span>
            <span class="info banner-text">{{ t(expired ? 'leaseExpired' : 'cached') }}</span>
            <span class="notice-action">{{ t('retry') }}</span>
          </button>
        </template>

        <div class="device-list">
          <DeviceIdChip
            :key="localDevice.id"
            :id="localDevice.id"
            :local-name="localDevice.name"
            @copied="showMessage(t('copied'))"
            @failed="showMessage(t('copyFailed'))"
          >
            <Globe2 />
          </DeviceIdChip>
          <template v-if="directory && me">
            <div
              v-for="d in sortedPeers"
              :key="d.id"
              class="device-row"
              :class="{ 'is-offline': !links[d.id] && (!d.online || directory.disconnected) }"
            >
              <button
                type="button"
                class="device-main"
                @click="openStageForPeer(d.id, d.name, d.kind)"
              >
                <span
                  class="device-avatar"
                  :class="{ 'is-online': Boolean(links[d.id]) || (d.online && !directory.disconnected) }"
                >
                  <component :is="peerIcon(d.kind)" />
                </span>
                <span class="info">
                  <AppTooltip :content="d.name" only-when-truncated block>
                    <span class="info-title">{{ d.name }}</span>
                  </AppTooltip>
                  <span class="info-sub">{{
                    links[d.id] ? linkLabel(links[d.id], t) :
                      t(directory.disconnected ? 'unknownPresence' : d.online ? 'online' : 'offline')
                  }}</span>
                </span>
              </button>

              <AppTooltip v-if="!directory.temporary" :content="t('manage')">
                <button
                  type="button"
                  class="icon-btn device-more"
                  :aria-label="t('manage')"
                  @click="
                    () => {
                      selected = d
                      alias = d.name
                      panel = 'edit'
                    }
                  "
                >
                  <Ellipsis />
                </button>
              </AppTooltip>
            </div>
          </template>
          <div v-else-if="guest" class="device-row">
            <button
              type="button"
              class="device-main"
              @click="openStageForPeer('', owner, 'desktop')"
            >
              <span class="device-avatar is-online">
                <Monitor />
              </span>
              <span class="info">
                <span class="info-title">{{ owner }}</span>
                <span class="info-sub">{{ t('until', { n: remaining }) }}</span>
              </span>
            </button>
            <AppTooltip :content="t('disconnect')">
              <button
                type="button"
                class="icon-btn is-danger"
                :aria-label="t('disconnect')"
                @click="disconnect"
              >
                <X />
              </button>
            </AppTooltip>
          </div>
        </div>

        <div v-if="directory && me && !sortedPeers.length" class="empty-state">
          <Artwork />
          <h2>{{ t('empty') }}</h2>
          <button
            v-if="!directory.temporary"
            type="button"
            class="btn btn-primary"
            @click="panel = 'grant'"
          >
            <Plus />{{ t('authorize') }}
          </button>
        </div>

        <template v-if="receivedDownloads.length">
          <div class="section-bar">
            <span class="section-label">{{ t('receivedDirection') }}</span>
          </div>
          <div class="group-card">
            <TransferCard
              v-for="rec in receivedDownloads"
              :key="rec.id"
              :name="rec.name"
              :bytes="rec.size"
              :time-label="fmt(rec.time)"
              :status="rec.status"
              :download-url="rec.url"
              @save="saveReceived(rec.url)"
              incoming
              can-delete
              @remove="removeRecord(rec.id)"
            />
          </div>
        </template>
      </div>

      <div v-else-if="page === 'clipboard'" class="content-wrap">
        <ClipboardPanel
          :items="clipboardItems"
          :sending="clipboardSending"
          can-save
          @send-text="handleSendWebClipboardText"
          @send-image="handleSendWebClipboardImage"
          :copy-item="copyWebClipboard"
          @save-item="saveWebClipboard"
          @remove-item="removeWebClipboard"
          @error="error"
        />
      </div>

      <div v-else class="content-wrap">
        <div v-if="!receiving && !records.length" class="empty-state">
          <div class="empty-icon">
            <History />
          </div>
          <h2>{{ t('webHistoryEmpty') }}</h2>
        </div>

        <template v-else>
          <template v-if="receiving">
            <div class="section-bar">
              <span class="section-label">{{ t('activeTransfers') }}</span>
            </div>
            <div class="group-card">
              <TransferCard
                :name="receiving.name"
                :bytes="receiving.size"
                :done-bytes="receiving.done"
                :status="receiving.phase"
                incoming
                active
                @cancel="cancelReceive"
              />
            </div>
          </template>

          <template v-for="group in groupedRecords" :key="group.key">
            <div class="section-bar">
              <span class="section-label">{{ t(dateGroupLabels[group.key]) }}</span>
            </div>
            <div class="group-card">
              <TransferCard
                v-for="rec in group.items"
                :key="rec.id"
                :name="rec.name"
                :bytes="rec.size"
                :time-label="formatHistoryTime(rec.time, group.key, locale)"
                :status="rec.status"
                :incoming="rec.incoming"
                :download-url="rec.url"
                @save="saveReceived(rec.url)"
                can-delete
                @remove="removeRecord(rec.id)"
              />
            </div>
          </template>
        </template>
      </div>
    </section>

    <div v-if="miniTransfer" class="mini-pill-dock">
      <button type="button" class="mini-transfer-pill" @click="openMiniStage">
        <span class="mini-dot" />
        <span class="mini-name">{{ miniTransfer.name }}</span>
        <span class="mini-pct">{{ t('status.' + miniTransfer.status) }} · {{ miniTransfer.pct }}%</span>
      </button>
    </div>

    <div class="bottom-dock">
      <footer class="status-foot">
        <Globe2 />
        <span>{{ t(footerHintKey) }} · {{ t('buildVersion') }}</span>
      </footer>
    </div>
  </template>

  <template v-else-if="joinStep">
    <section class="centered-view">
      <div class="centered-card is-text-center">
        <Artwork />
        <h1 class="page-title" aria-live="polite">
          {{ t(code ? 'verify' : 'joinStep.' + joinStep) }}
        </h1>
        <strong v-if="code" class="verify-code">{{ code }}</strong>
        <p v-if="code" class="info-sub">{{ t('wait') }}</p>
        <button type="button" class="btn btn-ghost" @click="reload">{{ t('cancel') }}</button>
      </div>
    </section>
    <div class="bottom-dock">
      <footer class="status-foot">
        <Globe2 />
        <span>{{ t(footerHintKey) }} · {{ t('buildVersion') }}</span>
      </footer>
    </div>
  </template>

  <template v-else>
    <section class="centered-view">
      <form class="centered-card" @submit.prevent="join">
        <Scanner
          v-if="scanning"
          @result="scanned"
          @error="
            () => {
              scanning = false
              error('camera')
            }
          "
        />
        <Artwork v-else-if="!joinError" />
        <h1 class="page-title guest-heading">{{ t('guestTitle') }}</h1>

        <div v-if="joinError" class="banner is-danger" role="alert">{{ t(joinError) }}</div>

        <label class="field-label">
          {{ t('myName') }}
          <input v-model="name" class="text-input" required maxlength="30" />
        </label>

        <div class="input-with-btn">
          <input
            v-model="invitation"
            class="text-input"
            :placeholder="t('guestPlaceholder')"
            maxlength="2048"
            required
          />
          <AppTooltip :content="t('scan')">
            <button
              class="icon-btn"
              type="button"
              :aria-label="t('scan')"
              @click="
                () => {
                  scanning = !scanning
                  joinError = message = ''
                }
              "
            >
              <component :is="scanning ? X : QrCode" />
            </button>
          </AppTooltip>
        </div>

        <button
          type="submit"
          class="btn btn-primary btn-block"
          :disabled="!invitation.trim() || !name.trim()"
        >
          <LockKeyhole />{{ t(joinError ? 'retry' : 'guestJoin') }}
        </button>

        <button
          class="btn btn-ghost btn-block"
          type="button"
          @click="
            () => {
              stopScan()
              signing = true
            }
          "
        >
          {{ t('signIn') }}
        </button>
      </form>
    </section>

    <div class="bottom-dock">
      <footer class="status-foot">
        <Globe2 />
        <span>{{ t(footerHintKey) }} · {{ t('buildVersion') }}</span>
      </footer>
    </div>
  </template>

  <ModalSheet
    v-if="panel || offer"
    :title="modalTitle"
    :dismissible="!offer"
    @close="panel = ''"
  >
    <template v-if="offer">
      <div class="modal-center">
        <strong class="break">{{ offer.name }}</strong>
        <span class="info-sub">
          {{ size(offer.size) }}
          <template v-if="offer.batch && offer.batch.count > 1">
            · {{ t('batchItemTag', { i: offer.batch.index, n: offer.batch.count }) }}
          </template>
        </span>
      </div>
    </template>

    <AccountPanel
      v-else-if="directory && me && panel === 'grant'"
      :center="directory"
      :me="me.name"
      :device-id="me.id"
      initial-grant
      in-modal
      :issue="grant"
      :busy="busy"
      :rename="rename"
      :logout="logout"
    />

    <template v-else-if="selected && panel === 'edit'">
      <div class="stack">
        <DeviceIdChip :id="selected.id" @copied="showMessage(t('copied'))" @failed="showMessage(t('copyFailed'))" />
        <ConnectionDetails :link="links[selected.id]" :idle="t('noLink')" />
        <label class="field-label">
          {{ t('rename') }}
          <input v-model="alias" class="text-input" maxlength="30" />
        </label>
      </div>
    </template>

    <template v-else-if="panel === 'remove'">
      <p class="modal-copy break">{{ t('sure', { name: selected?.name }) }}</p>
    </template>

    <template v-else-if="panel === 'clear'">
      <p class="modal-copy">{{ t('sureClear') }}</p>
    </template>

    <template
      v-if="offer || (selected && panel === 'edit') || panel === 'remove' || panel === 'clear'"
      #footer
    >
      <div v-if="offer" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="answer(false)">
          {{ t('deny') }}
        </button>
        <button type="button" class="btn btn-primary" @click="answer(true)">
          {{ t('accept') }}
        </button>
      </div>

      <template v-else-if="selected && panel === 'edit'">
        <button
          type="button"
          class="btn btn-primary btn-block"
          :disabled="!alias.trim()"
          @click="edit(false)"
        >
          {{ t('save') }}
        </button>
        <button type="button" class="btn btn-ghost is-danger btn-block" @click="panel = 'remove'">
          {{ t('remove') }}
        </button>
      </template>

      <div v-else-if="panel === 'remove'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="panel = ''">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" @click="edit(true)">
          {{ t('remove') }}
        </button>
      </div>

      <div v-else-if="panel === 'clear'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="panel = ''">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" @click="clearRecords">
          {{ t('clear') }}
        </button>
      </div>
    </template>
  </ModalSheet>

  <button v-if="message" type="button" role="status" class="toast" @click="message = ''">
    {{ message }}
  </button>
</template>

<style scoped>
.stage-drop-shell {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.guest-heading {
  text-align: center;
}

.modal-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  text-align: center;
}

.modal-copy {
  margin: 0;
  font-size: 13.5px;
  color: var(--ink-secondary);
  text-align: center;
}
</style>
