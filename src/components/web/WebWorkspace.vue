<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronRight, Cloud, RefreshCw, Search, Trash2 } from 'lucide-vue-next'
import type { Center, ConnectionInvite, Credentials, Grant, LinkProof, Provider } from '../../account'
import { accountLabelFor, accountProviderFor } from '../../pool/providers'
import { finishLogin, takeIntent } from '../../pool/oauth'
import { connectionLink, parseConnectionCode } from '../../utils/connectionCode'
import { formatHistoryTime, type DateGroupKey } from '../../utils/format'
import { isWebCopyableImage } from '../../utils/image'
import type { LinkInfo } from '../../utils/links'
import type { Member } from '../../web/directory'
import type { SessionRecord } from '../../web/records'
import AppTooltip from '../AppTooltip.vue'
import Artwork from '../../Artwork.vue'
import ClipboardPanel, { type ClipboardDisplayItem } from '../ClipboardPanel.vue'
import DesktopSettings from '../DesktopSettings.vue'
import BatchActivity from '../BatchActivity.vue'
import type { Batch } from '../../account'
import TransferCard from '../TransferCard.vue'
import type { StageMode } from '../TransferStage.vue'
import type { WinNavKey } from '../win/WinShell.vue'
import WebConnectView from './WebConnectView.vue'
import WebDevicesView from './WebDevicesView.vue'
import WebLoginView from './WebLoginView.vue'
import WebShell from './WebShell.vue'
import '../../styles/win-shell.css'
import '../../styles/web-shell.css'

const props = defineProps<{
  restoring: boolean
  joinStep?: string
  joinCode?: string
  joinError?: string
  directory?: Center
  expired?: boolean
  localDevice?: { id: string; name: string }
  deviceName: string
  peers: Member[]
  batches: Batch[]
  links: Record<string, LinkInfo>
  guestOwner?: string
  guestRemaining?: number
  receivedDownloads: SessionRecord[]
  records: SessionRecord[]
  groupedRecords: Array<{ key: DateGroupKey; items: SessionRecord[] }>
  receiving?: {
    peerId: string
    peerName: string
    name: string
    size: number
    done: number
    phase: string
  }
  clipboardItems: ClipboardDisplayItem[]
  clipboardUnread: number
  clipboardSending: boolean
  clipboardSyncing: boolean
  autoReceive: boolean
  busy: boolean
  message: string
  stageOpen: boolean
  stagePeerId: string
  stagePeerName: string
  stagePeerKind: string
  stagePeerMeta: string
  stagePeerOnline: boolean
  stageMode: StageMode
  stageDirection: 'send' | 'receive'
  stagePhase?: string
  stageFileName?: string
  stageDoneBytes?: number
  stageTotalBytes?: number
  stageBatchMeta: {
    id?: string
    index: number
    count: number
    kind?: string
    doneBytes: number
    totalBytes: number
  }
  stageOutcome?: {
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
  saveAll?: boolean
  dragActive?: boolean
  miniTransfer?: { label: string; percent: number }
  formatTime: (secs: number) => string
  issueGrant: () => Promise<ConnectionInvite>
  connectWithCode: (code: string) => Promise<boolean>
  signIn: (data: Credentials) => Promise<void>
  retryRegistration?: () => Promise<void>
  linkIdentity: (proof: LinkProof) => Promise<void>
  updatePool: (community: boolean) => Promise<void>
  rename: (v: string) => Promise<void>
  logout: () => Promise<void>
  joinGuestWithCode: (code: string) => Promise<void>
  copyClipboard: (id: string) => Promise<boolean>
}>()

const emit = defineEmits<{
  navChange: [nav: WinNavKey]
  clearClipboardUnread: []
  dismissToast: []
  cancelJoin: []
  sync: []
  openPeer: [id: string, name: string, kind: string]
  reorderPeer: [fromId: string, toId: string]
  leaveStage: []
  pickFiles: []
  cancelTransfer: []
  stopBatch: [id: string]
  cancelItem: [id: string, index: number]
  retryBatch: [peer: string]
  retryTransfer: []
  saveReceived: [url?: string, all?: boolean]
  resetTransfer: []
  openMiniTransfer: []
  dragOver: []
  dragLeave: []
  dropFiles: [event: DragEvent]
  editPeer: [peer: Member]
  disconnectGuest: []
  sendClipboardText: [text: string]
  sendClipboardImage: [bytes: Uint8Array, dataUrl: string]
  saveClipboard: [id: string]
  removeClipboard: [id: string]
  clearClipboard: []
  refreshClipboard: []
  clipboardError: [code: string]
  cancelReceive: []
  copyRecordImage: [id: string]
  removeRecord: [id: string]
  requestClearHistory: []
  toggleAutoReceive: []
  openRepo: []
  authorize: []
  requestLogout: []
  notify: [msg: string]
}>()

const { t, locale, te } = useI18n()

const transferGroups = computed(() => (props.batches).filter(b =>
  b.running || b.items.some(item => item.status === 'cancelled' || item.status === 'failed')))
const transferCount = computed(() => (props.receiving ? 1 : 0) + transferGroups.value.reduce(
  (n, b) => n + b.items.filter(i => i.status === 'queued' || i.status === 'sending').length, 0))
const activeNav = ref<WinNavKey>('home')
const initializedLanding = ref(false)
const connecting = ref(false)
const clipboardSearchOpen = ref(false)

const dateGroupLabels: Record<DateGroupKey, string> = {
  today: 'dateToday',
  yesterday: 'dateYesterday',
  earlier: 'dateEarlier',
}

const accountProvider = computed(() => accountProviderFor(props.directory))
const accountLabel = computed(() => accountLabelFor(props.directory, id => t('auth.' + id)))

watch(
  activeNav,
  (nav) => {
    emit('navChange', nav)
    if (nav !== 'clipboard' && clipboardSearchOpen.value) {
      clipboardSearchOpen.value = false
    }
  },
  { immediate: true },
)

watch(
  () => [props.restoring, Boolean(props.directory), Boolean(props.guestOwner)] as const,
  ([restoring, hasDir, hasGuest]) => {
    if (restoring || initializedLanding.value) return
    initializedLanding.value = true
    const linking = hasDir && new URLSearchParams(location.search).get('login') === 'link'
    activeNav.value = linking ? 'settings' : hasDir || hasGuest ? 'devices' : 'home'
  },
  { immediate: true },
)

watch(
  () => Boolean(props.directory),
  (loggedIn, wasLoggedIn) => {
    if (loggedIn && !wasLoggedIn && (activeNav.value === 'login' || activeNav.value === 'home')) {
      activeNav.value = new URLSearchParams(location.search).get('login') === 'link' ? 'settings' : 'devices'
    }
  },
)

watch(
  () => Boolean(props.guestOwner),
  (paired, wasPaired) => {
    if (paired && !wasPaired && activeNav.value === 'home') {
      activeNav.value = 'devices'
    }
  },
)

watch(
  () => props.stageOpen,
  (open) => {
    if (open && activeNav.value !== 'devices') {
      activeNav.value = 'devices'
    }
  },
)

onMounted(async () => {
  if (new URLSearchParams(location.search).get('login') !== 'web') return
  try {
    const intent = takeIntent()
    if (!intent.name || intent.link || intent.challenge) throw 'invalid'
    const result = await finishLogin<Grant & { provider: Provider }>()
    if (result.provider !== intent.provider || !result.token) throw 'invalid'
    await props.signIn({
      op: 'redeem',
      url: location.origin,
      token: result.token,
      name: intent.name,
      remember: intent.remember === true,
    })
    activeNav.value = 'devices'
  } catch (e) {
    history.replaceState(null, '', '/')
    if (e === 'registrationPending') {
      initializedLanding.value = true
      activeNav.value = 'login'
    }
    const key = typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'pool.loginFailed'
    emit('notify', t(key))
  }
})

function selectNav(next: WinNavKey) {
  if (next !== 'devices' && props.stageOpen) {
    emit('leaveStage')
  }
  activeNav.value = next
  if (next === 'clipboard') {
    emit('clearClipboardUnread')
  }
}

async function handleConnectCode(raw: string) {
  if (connecting.value) return
  const parsed = parseConnectionCode(raw)
  if (!parsed || parsed.kind === 'lan') {
    emit('notify', t('error.invite'))
    return
  }

  if (parsed.kind === 'grant' || parsed.kind === 'short') {
    if (props.directory) {
      emit('notify', t('error.bound'))
      return
    }
    if (parsed.url && parsed.url !== location.origin) {
      if (parsed.kind === 'short') {
        location.assign(connectionLink(parsed.url, parsed.code))
        return
      }
      emit('notify', t('error.wrongServer'))
      return
    }
    connecting.value = true
    try {
      if (parsed.kind === 'short') {
        if (!await props.connectWithCode(parsed.code)) return
      } else {
        await props.signIn({
          op: 'redeem',
          url: parsed.url,
          token: parsed.token,
          name: props.deviceName.trim() || t('defaultName'),
          remember: true,
        })
      }
      activeNav.value = 'devices'
    } catch (e) {
      const key = typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed'
      emit('notify', t(key))
    } finally {
      connecting.value = false
    }
    return
  }

  if (props.directory) {
    emit('notify', t('error.bound'))
    return
  }
  await props.joinGuestWithCode(parsed.ticket)
}

watch(() => props.restoring, (restoring) => {
  if (restoring) return
  const params = new URLSearchParams(location.hash.slice(1))
  const code = params.get('connect')
  if (code) {
    history.replaceState(history.state, '', location.pathname + location.search)
    void handleConnectCode(code)
  }
}, { immediate: true })

async function handleSignIn(data: Credentials) {
  await props.signIn(data)
  activeNav.value = 'devices'
}
</script>

<template>
  <WebShell
    :active="activeNav"
    :clipboard-badge="clipboardUnread"
    :history-badge="transferCount"
    :account-label="accountLabel"
    :account-provider="accountProvider"
    :toast="message"
    :mini-transfer="activeNav === 'history' || activeNav === 'devices' ? undefined : miniTransfer"
    @select="selectNav"
    @open-mini-transfer="emit('openMiniTransfer')"
    @dismiss-toast="emit('dismissToast')"
  >
    <div v-if="restoring && !directory" class="win-center-stage">
      <span class="win-muted-copy">{{ t('loading') }}</span>
    </div>

    <section v-else-if="joinStep" class="win-center-stage">
      <div class="win-state-box win-stagger-1">
        <Artwork />
        <h2 class="win-state-title" aria-live="polite">
          {{ t(joinCode ? 'verify' : 'joinStep.' + joinStep) }}
        </h2>
        <strong v-if="joinCode" class="verify-code">{{ joinCode }}</strong>
        <p v-if="joinCode" class="win-muted-copy">{{ t('wait') }}</p>
        <div class="win-state-actions">
          <button type="button" class="win-soft-btn" @click="emit('cancelJoin')">
            {{ t('cancel') }}
          </button>
        </div>
      </div>
    </section>

    <WebConnectView
      v-else-if="activeNav === 'home'"
      :center="directory"
      :busy="connecting || busy"
      :error-hint="joinError"
      :issue-grant="issueGrant"
      @connect="handleConnectCode"
      @sign-in="selectNav('login')"
      @notify="emit('notify', $event)"
    />

    <WebDevicesView
      v-else-if="activeNav === 'devices'"
      :local-device="localDevice"
      :directory="directory"
      :expired="expired"
      :restoring="restoring"
      :peers="peers"
      :links="links"
      :guest-owner="guestOwner"
      :guest-remaining="guestRemaining"
      :received-downloads="receivedDownloads"
      :format-time="formatTime"
      :stage-open="stageOpen"
      :stage-peer-id="stagePeerId"
      :stage-peer-name="stagePeerName"
      :stage-peer-kind="stagePeerKind"
      :stage-peer-meta="stagePeerMeta"
      :stage-peer-online="stagePeerOnline"
      :stage-mode="stageMode"
      :stage-direction="stageDirection"
      :stage-phase="stagePhase"
      :stage-file-name="stageFileName"
      :stage-done-bytes="stageDoneBytes"
      :stage-total-bytes="stageTotalBytes"
      :stage-batch-meta="stageBatchMeta"
      :stage-outcome="stageOutcome"
      :save-all="saveAll"
      :drag-active="dragActive"
      @add-device="selectNav('home')"
      @sync="emit('sync')"
      @open-peer="(id, name, kind) => emit('openPeer', id, name, kind)"
      @reorder-peer="(fromId, toId) => emit('reorderPeer', fromId, toId)"
      @leave-stage="emit('leaveStage')"
      @pick-files="emit('pickFiles')"
      :batches="batches"
      @cancel-item="(id, index) => emit('cancelItem', id, index)"
      @cancel-transfer="emit('cancelTransfer')"
      @retry-transfer="emit('retryTransfer')"
      @save-received="(url, all) => emit('saveReceived', url, all)"
      @reset-transfer="emit('resetTransfer')"
      @drag-over="emit('dragOver')"
      @drag-leave="emit('dragLeave')"
      @drop-files="emit('dropFiles', $event)"
      @edit-peer="emit('editPeer', $event)"
      @disconnect-guest="emit('disconnectGuest')"
      @remove-record="emit('removeRecord', $event)"
      @notify="emit('notify', $event)"
    />

    <section v-else-if="activeNav === 'clipboard'" class="win-scroll win-stagger-1">
      <div class="win-page-head">
        <h1 class="win-page-title">{{ t('navClipboard') }}</h1>
        <div class="win-head-actions">
          <AppTooltip v-if="clipboardItems.length" :content="t('clipboardSearch')">
            <button
              type="button"
              class="win-soft-btn win-search-toggle"
              :class="{ 'is-active': clipboardSearchOpen }"
              :aria-label="t('clipboardSearch')"
              :aria-pressed="clipboardSearchOpen"
              @click="clipboardSearchOpen = !clipboardSearchOpen"
            >
              <Search />
            </button>
          </AppTooltip>
          <AppTooltip v-if="directory" :content="t('refresh')">
            <button
              type="button"
              class="win-soft-btn win-search-toggle"
              :disabled="clipboardSyncing"
              :aria-label="t('refresh')"
              @click="emit('refreshClipboard')"
            >
              <RefreshCw :class="{ 'win-spin': clipboardSyncing }" />
            </button>
          </AppTooltip>
          <button
            v-if="clipboardItems.length"
            type="button"
            class="win-soft-btn win-clear-btn"
            @click="emit('clearClipboard')"
          >
            <Trash2 />
            <span>{{ t('clear') }}</span>
          </button>
        </div>
      </div>

      <ClipboardPanel
        v-model:search-open="clipboardSearchOpen"
        external-search-control
        :items="clipboardItems"
        :sending="clipboardSending"
        can-save
        :copy-item="copyClipboard"
        @send-text="emit('sendClipboardText', $event)"
        @send-image="(bytes, dataUrl) => emit('sendClipboardImage', bytes, dataUrl)"
        @save-item="emit('saveClipboard', $event)"
        @remove-item="emit('removeClipboard', $event)"
        @error="emit('clipboardError', $event)"
      />
    </section>

    <section v-else-if="activeNav === 'history'" class="win-scroll win-stagger-1">
      <div class="win-page-head">
        <h1 class="win-page-title">{{ t('navHistory') }}</h1>
        <button
          v-if="records.length"
          type="button"
          class="win-soft-btn win-clear-btn"
          @click="emit('requestClearHistory')"
        >
          <Trash2 />
          <span>{{ t('clear') }}</span>
        </button>
      </div>

      <BatchActivity
        v-for="group in transferGroups" :key="group.id" :batch="group" compact :collapsible="transferGroups.length > 1"
        :peer-name="peers.find(p => p.id === group.peer)?.name || guestOwner"
        @cancel-item="(id, index) => emit('cancelItem', id, index)"
        @stop="emit('stopBatch', $event)"
        @retry="emit('retryBatch', $event)"
      />
      <div v-if="receiving" class="win-history-group">
        <div class="section-bar">
          <span class="section-label">{{ t('activeTransfers') }}</span>
        </div>
        <div class="group-card">
          <TransferCard
            :name="receiving.name"
            :peer-name="receiving.peerName"
            :bytes="receiving.size"
            :done-bytes="receiving.done"
            :status="receiving.phase"
            incoming
            active
            @cancel="emit('cancelReceive')"
          />
        </div>
      </div>

      <template v-if="groupedRecords.length">
        <div v-for="group in groupedRecords" :key="group.key" class="win-history-group">
          <div class="section-bar">
            <span class="section-label">{{ t(dateGroupLabels[group.key]) }}</span>
          </div>
          <div class="group-card">
            <TransferCard
              v-for="rec in group.items"
              :key="rec.id"
              :name="rec.name"
              :peer-name="rec.peerName"
              :bytes="rec.size"
              :time-label="formatHistoryTime(rec.time, group.key, locale)"
              :status="rec.status"
              :incoming="rec.incoming"
              :download-url="rec.url"
              :can-copy-image="Boolean(rec.incoming && rec.status === 'done' && rec.blob && isWebCopyableImage(rec.name))"
              can-delete
              @save="emit('saveReceived', rec.url, false)"
              @copy-image="emit('copyRecordImage', rec.id)"
              @remove="emit('removeRecord', rec.id)"
            />
          </div>
        </div>
      </template>

      <div v-else-if="!transferGroups.length && !receiving" class="win-empty-history">
        <span class="win-muted-copy">{{ t('webHistoryEmpty') }}</span>
      </div>
    </section>

    <section v-else-if="activeNav === 'settings'" class="win-scroll win-stagger-1">
      <div class="win-page-head">
        <h1 class="win-page-title">{{ t('navSettings') }}</h1>
      </div>

      <button
        v-if="!directory"
        type="button"
        class="web-mobile-signin-card is-settings"
        @click="selectNav('login')"
      >
        <span class="web-signin-icon-tile" aria-hidden="true">
          <Cloud />
        </span>
        <span class="web-signin-label">{{ t('signIn') }}</span>
        <ChevronRight class="web-signin-chevron" />
      </button>

      <DesktopSettings
        modal-actions
        hide-guest-account-card
        :center="directory"
        :update-pool="updatePool"
        :link-identity="linkIdentity"
        :me="localDevice?.name"
        :id="localDevice?.id"
        :auto-all="autoReceive"
        :busy="busy"
        :issue="issueGrant"
        :rename="rename"
        :logout="logout"
        @login="selectNav('login')"
        @authorize="emit('authorize')"
        @request-logout="emit('requestLogout')"
        @toggle-auto-all="emit('toggleAutoReceive')"
        @open-repo="emit('openRepo')"
      />
    </section>

    <WebLoginView
      v-else-if="activeNav === 'login'"
      :device-name="deviceName"
      :submit="handleSignIn"
      :retry-registration="retryRegistration"
    />
  </WebShell>
</template>

<style scoped>
.win-muted-copy {
  font-size: 13px;
  color: var(--win-ink-3);
}

.win-state-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 14px;
}

.win-state-title {
  margin: 0;
  font-size: 19px;
  font-weight: 600;
  color: var(--win-ink);
}

.win-state-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
}

.win-head-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.win-search-toggle {
  width: 32px;
  height: 32px;
  padding: 0;
  color: var(--win-ink-2);
}

.win-search-toggle svg {
  width: 14px;
  height: 14px;
}

.win-search-toggle.is-active {
  background: var(--win-soft-hover);
  color: var(--win-ink);
}

.win-clear-btn {
  height: 32px;
  padding: 0 12px;
  font-size: 12px;
  gap: 6px;
  color: var(--win-danger);
}

.win-clear-btn svg {
  width: 13.5px;
  height: 13.5px;
}

.win-history-group {
  margin-bottom: 16px;
}

.win-empty-history {
  padding: 84px 0;
  text-align: center;
}
</style>
