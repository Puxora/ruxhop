<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Globe2,
  QrCode,
  FileUp,
  LockKeyhole,
  X,
  Ellipsis,
  Send,
  Monitor,
  ArrowLeft,
  RefreshCw,
  History,
  Trash2,
  Plus,
} from 'lucide-vue-next'
import Artwork from './Artwork.vue'
import Scanner from './Scanner.vue'
import AccountPanel from './AccountPanel.vue'
import CenterLogin from './CenterLogin.vue'
import BatchPanel from './BatchPanel.vue'
import ModalSheet from './components/ModalSheet.vue'
import TabBar, { type TabItem } from './components/TabBar.vue'
import TransferCard from './components/TransferCard.vue'
import DesktopSettings from './components/DesktopSettings.vue'
import { useDirectory, type Member } from './web/directory'
import type { Credentials } from './account'
import { useBatch, type BatchRecord } from './web/batch'
import {
  cleanupStaleParts,
  MEMORY_FALLBACK_LIMIT,
  openReceiveSink,
  supportsOpfs,
  type ReceiveSink,
} from './web/storage'
import { getBrowserDeviceName } from './deviceName'
import { size } from './i18n'
import type { Guest } from './wasm/relayleaf_web'

interface SessionRecord {
  id: string
  name: string
  size: number
  status: string
  incoming: boolean
  time: number
  url?: string
  cleanup?: () => Promise<void>
}

interface IncomingOffer {
  name: string
  size: number
  key: string
  sender: string
}

interface ActiveReceive {
  name: string
  size: number
  done: number
  phase: string
}

const props = defineProps<{ settingsOpen?: boolean }>()
const emit = defineEmits<{ 'update:settingsOpen': [value: boolean] }>()

const { t, locale, te } = useI18n()
const opfsReady = supportsOpfs()
const invitation = ref('')
const name = ref(getBrowserDeviceName())

type JoinStep = 'guestModule' | 'guestInit' | 'guestLookup' | 'guestConnect' | 'guestApproval'
const joinStep = ref<JoinStep>()
const joinError = ref('')
const guest = shallowRef<Guest>()
const message = ref('')
const code = ref('')
const owner = ref('')
const remaining = ref(60)
const input = ref<HTMLInputElement>()
const scanning = ref(false)
const records = ref<SessionRecord[]>([])
const offer = ref<IncomingOffer>()
const receiving = ref<ActiveReceive>()
const signing = ref(false)
const panel = ref('')
const selected = ref<Member>()
const alias = ref('')
const target = ref('')
const grantText = ref('')
const page = ref<'home' | 'history'>('home')

let recordSeq = 0

function pushRecord(entry: Omit<SessionRecord, 'id' | 'time'>) {
  records.value.unshift({
    ...entry,
    id: `${Date.now()}-${++recordSeq}`,
    time: Math.floor(Date.now() / 1000),
  })
  if (records.value.length > 100) {
    const removed = records.value.pop()
    if (removed?.cleanup) void removed.cleanup()
    else if (removed?.url) URL.revokeObjectURL(removed.url)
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
const sendPercent = computed(() =>
  Math.min(100, Math.max(0, Math.round((progress.value / (total.value || 1)) * 100))),
)
const recvPercent = computed(() => {
  if (!receiving.value) return 0
  return Math.min(
    100,
    Math.max(0, Math.round((receiving.value.done / (receiving.value.size || 1)) * 100)),
  )
})
const receivedDownloads = computed(() => records.value.filter((r) => Boolean(r.url)))

const {
  directory,
  endpoint,
  me,
  peers,
  restoring,
  expired,
  login,
  sync,
  remove,
  rename,
  logout,
  grant,
} = useDirectory(handle, reset, error)

const connected = computed(() => Boolean((directory.value && me.value) || guest.value))

const tabItems = computed<TabItem[]>(() => [
  { key: 'home', label: t('home'), icon: Monitor },
  {
    key: 'history',
    label: t('history'),
    icon: History,
    badge: (receiving.value ? 1 : 0) + records.value.length || undefined,
  },
])

const footerHintKey = computed(() => {
  if (directory.value) return opfsReady ? 'accountLimit' : 'accountLimitFallback'
  return opfsReady ? 'webLimit' : 'webLimitFallback'
})

function switchPage(key: string) {
  if (key === 'home' || key === 'history') {
    page.value = key
  }
}

const fmt = (secs: number) =>
  new Date(secs * 1000).toLocaleString(locale.value, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })

function closeSettings() {
  emit('update:settingsOpen', false)
}

watch(
  () => directory.value?.account,
  () => {
    panel.value = ''
    page.value = 'home'
    closeSettings()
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

function removeRecord(id: string) {
  const idx = records.value.findIndex((r) => r.id === id)
  if (idx === -1) return
  const [removed] = records.value.splice(idx, 1)
  if (removed?.cleanup) void removed.cleanup()
  else if (removed?.url) URL.revokeObjectURL(removed.url)
}

function clearRecords() {
  for (const r of records.value) {
    if (r.cleanup) void r.cleanup()
    else if (r.url) URL.revokeObjectURL(r.url)
  }
  records.value = []
  panel.value = ''
}

function reset() {
  void answer(false)
  receiving.value = undefined
  panel.value = ''
  clear()
  clearRecords()
  page.value = 'home'
}

function choose(id: string) {
  target.value = id
  input.value?.click()
}

function scanned(value: string) {
  scanning.value = false
  if (value.startsWith('relayleaf:login:1:')) {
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
  try {
    const sink = await openReceiveSink(current.key, current.size, (completed) => {
      pushRecord({
        name: current.name,
        size: current.size,
        status: 'done',
        incoming: true,
        url: completed.url,
        cleanup: completed.cleanup,
      })
    })
    resolver(sink)
  } catch (e) {
    error(e)
    resolver(false)
  }
}

function cancelReceive() {
  const ep = guest.value || endpoint.value
  ep?.cancel_receive()
}

function handle(raw: string) {
  const e = JSON.parse(raw)
  switch (e.type) {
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
      offer.value = {
        name: e.file.name,
        size: e.file.size,
        key: e.key,
        sender: peers.value.find((m) => m.id === e.peer)?.name || owner.value,
      }
      return new Promise<ReceiveSink | false>((resolve) => {
        resolveOffer = resolve
        window.setTimeout(() => {
          if (resolveOffer === resolve) void answer(false)
        }, 95000)
      })
    }
    case 'recvProgress':
      receiving.value = {
        name: e.name,
        size: e.size,
        done: e.done,
        phase: e.phase,
      }
      break
    case 'recvDone':
      receiving.value = undefined
      break
    case 'recvEnded':
      if (receiving.value) {
        pushRecord({
          name: receiving.value.name,
          size: receiving.value.size,
          status: e.status === 'cancelled' ? 'cancelled' : 'failed',
          incoming: true,
        })
      }
      receiving.value = undefined
      break
    case 'withdrawn':
      void answer(false)
      break
    case 'failed':
      void answer(false)
      receiving.value = undefined
      error(e.error || 'failed')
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
}

async function join() {
  if (joinStep.value || guest.value) return
  if (invitation.value.trim().startsWith('relayleaf:login:1:'))
    return scanned(invitation.value.trim())
  message.value = ''
  joinError.value = ''
  joinStep.value = 'guestModule'
  stopScan()
  try {
    const api = await import('./wasm/relayleaf_web')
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

async function pick() {
  const files = Array.from(input.value?.files || [])
  if (input.value) input.value.value = ''
  const ep = guest.value || endpoint.value
  if (!ep || !files.length) return
  message.value = ''
  await send(ep, target.value, files).catch(error)
}

async function retry() {
  const ep = guest.value || endpoint.value
  if (ep && batch.value) await send(ep, batch.value.peer).catch(error)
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
    v-else-if="signing"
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

  <template v-else-if="settingsOpen">
    <div class="subpage-bar">
      <button type="button" class="subpage-back" @click="closeSettings">
        <ArrowLeft />
        <span>{{ t('settings') }}</span>
      </button>
    </div>
    <section class="scroll-area">
      <DesktopSettings
        :center="directory"
        :me="me?.name"
        :busy="busy"
        :issue="grant"
        :rename="rename"
        :logout="logout"
      />
    </section>
  </template>

  <template v-else-if="connected">
    <TabBar
      :model-value="page"
      :tabs="tabItems"
      :label="t('title')"
      @update:model-value="switchPage"
    />

    <div v-if="page === 'home' && directory && me" class="page-toolbar">
      <span class="page-toolbar-title">
        <template v-if="peers.length">{{ t('deviceCount', { n: peers.length }) }}</template>
      </span>
      <div class="page-toolbar-actions">
        <button type="button" class="icon-btn" :title="t('refresh')" @click="sync">
          <RefreshCw />
        </button>
        <button
          v-if="!directory.temporary && peers.length"
          type="button"
          class="icon-btn is-primary"
          :title="t('authorize')"
          @click="panel = 'grant'"
        >
          <Plus />
        </button>
      </div>
    </div>

    <div v-else-if="page === 'history' && records.length" class="page-toolbar">
      <span class="page-toolbar-title" />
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
            v-if="directory.disconnected || expired"
            type="button"
            class="banner is-danger"
            @click="sync"
          >
            <span class="info">{{ t(expired ? 'leaseExpired' : 'cached') }}</span>
            <RefreshCw />
          </button>

          <div v-if="!peers.length" class="empty-state">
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

          <div v-else class="card-grid">
            <div v-for="d in peers" :key="d.id" class="device-card">
              <button
                type="button"
                class="device-main"
                :title="t('sendTo', { name: d.name })"
                :disabled="busy || expired"
                @click="choose(d.id)"
              >
                <span
                  class="device-avatar"
                  :class="{ 'is-online': d.online && !directory.disconnected }"
                >
                  <component :is="d.kind === 'web' ? Globe2 : Monitor" />
                </span>
                <span class="info">
                  <span class="info-title">{{ d.name }}</span>
                  <span class="info-sub">{{
                    t(directory.disconnected ? 'unknownPresence' : d.online ? 'online' : 'offline')
                  }}</span>
                </span>
                <Send class="send-cue" />
              </button>

              <button
                v-if="!directory.temporary"
                type="button"
                class="icon-btn"
                :title="t('manage')"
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
            </div>
          </div>
        </template>

        <template v-else-if="guest">
          <div class="device-card">
            <div class="device-main guest-peer">
              <span class="device-avatar is-online">
                <Globe2 />
              </span>
              <span class="info">
                <span class="info-title">{{ owner }}</span>
                <span class="info-sub">{{ t('until', { n: remaining }) }}</span>
              </span>
            </div>
            <button
              type="button"
              class="icon-btn is-danger"
              :title="t('disconnect')"
              @click="disconnect"
            >
              <X />
            </button>
          </div>

          <button
            type="button"
            class="btn btn-primary btn-block"
            :disabled="busy"
            @click="choose('')"
          >
            <FileUp />{{ t('shareFile') }}
          </button>
        </template>

        <template v-if="receivedDownloads.length">
          <div class="section-bar">
            <span class="section-label">{{ t('receivedDirection') }}</span>
          </div>
          <TransferCard
            v-for="rec in receivedDownloads"
            :key="rec.id"
            :name="rec.name"
            :bytes="rec.size"
            :time-label="fmt(rec.time)"
            :status="rec.status"
            :download-url="rec.url"
            incoming
            can-delete
            @remove="removeRecord(rec.id)"
          />
        </template>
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
            <TransferCard
              :name="receiving.name"
              :bytes="receiving.size"
              :done-bytes="receiving.done"
              :status="receiving.phase"
              incoming
              active
              @cancel="cancelReceive"
            />
          </template>

          <template v-if="records.length">
            <div v-if="receiving" class="section-bar">
              <span class="section-label">{{ t('recentTransfers') }}</span>
            </div>
            <TransferCard
              v-for="rec in records"
              :key="rec.id"
              :name="rec.name"
              :bytes="rec.size"
              :time-label="fmt(rec.time)"
              :status="rec.status"
              :incoming="rec.incoming"
              :download-url="rec.url"
              can-delete
              @remove="removeRecord(rec.id)"
            />
          </template>
        </template>
      </div>
    </section>

    <div class="bottom-dock">
      <div v-if="receiving && page !== 'history'" class="activity-bar">
        <div class="activity-head">
          <b>{{ receiving.name }}</b>
          <div class="activity-right">
            <span class="pill is-active">{{ t('status.' + receiving.phase) }} · {{ recvPercent }}%</span>
            <button
              type="button"
              class="icon-btn is-danger"
              :title="t('cancel')"
              @click="cancelReceive"
            >
              <X />
            </button>
          </div>
        </div>
        <div class="progress-track">
          <div class="progress-fill" :style="{ width: `${recvPercent}%` }" />
        </div>
      </div>

      <div v-if="busy" class="activity-bar" :aria-label="t('fileProgress')">
        <div class="activity-head">
          <b>{{ t('status.' + sendPhase) }}</b>
          <span class="pill is-active">{{ sendPercent }}%</span>
        </div>
        <div class="progress-track">
          <div class="progress-fill" :style="{ width: `${sendPercent}%` }" />
        </div>
      </div>

      <BatchPanel
        v-if="batch"
        :batch="batch"
        :fraction="progress / (total || 1)"
        @retry="retry"
        @clear="clear"
        @stop="stop"
      />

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
          <button
            class="icon-btn"
            type="button"
            :title="t('scan')"
            @click="
              () => {
                scanning = !scanning
                joinError = message = ''
              }
            "
          >
            <component :is="scanning ? X : QrCode" />
          </button>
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
        <span class="info-sub">{{ size(offer.size) }}</span>
      </div>
    </template>

    <AccountPanel
      v-else-if="directory && me && panel === 'grant'"
      :center="directory"
      :me="me.name"
      initial-grant
      :issue="grant"
      :busy="busy"
      :rename="rename"
      :logout="logout"
    />

    <template v-else-if="selected && panel === 'edit'">
      <div class="stack">
        <span class="id-chip break">{{ selected.id }}</span>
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
.guest-heading {
  text-align: center;
}

.guest-peer {
  cursor: default;
}

.activity-right {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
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
  font-size: 14px;
  color: var(--ink-secondary);
  text-align: center;
}

.id-chip {
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--surface-subtle);
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}
</style>
