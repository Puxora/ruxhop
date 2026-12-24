<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search, Trash2 } from 'lucide-vue-next'
import type { ConnectionInvite, Credentials, LinkProof } from '../../account'
import { accountLabelFor, accountProviderFor } from '../../pool/providers'
import type { Device, Job, UpdateInfo, UpdateState, View } from '../../desktop'
import { formatHistoryTime, type DateGroupKey } from '../../utils/format'
import { isDesktopCopyableImage } from '../../utils/image'
import { parseConnectionCode } from '../../utils/connectionCode'
import { useMacShortcuts } from '../../composables/useMacShortcuts'
import { activeCenter } from '../../composables/useDesktopGrants'
import { useServiceConfig } from '../../composables/useServiceConfig'
import AppTooltip from '../AppTooltip.vue'
import Artwork from '../../Artwork.vue'
import ClipboardPanel, { type ClipboardDisplayItem } from '../ClipboardPanel.vue'
import DesktopSettings from '../DesktopSettings.vue'
import BatchActivity from '../BatchActivity.vue'
import TransferCard from '../TransferCard.vue'
import type { StageMode } from '../TransferStage.vue'
import WinCodeView from './WinCodeView.vue'
import WinDevicesView from './WinDevicesView.vue'
import WinLoginView from './WinLoginView.vue'
import WinServiceCard from './WinServiceCard.vue'
import WinShell, { type WinNavKey } from './WinShell.vue'

const props = defineProps<{
  mac?: boolean
  modalOpen?: boolean
  loggingOut: boolean
  view?: View
  devices: Device[]
  activeJobs: Job[]
  recentJobs: Job[]
  groupedRecentJobs: Array<{ key: DateGroupKey; items: Job[] }>
  clipboardItems: ClipboardDisplayItem[]
  clipboardUnread: number
  clipboardSending: boolean
  host: boolean
  sending: boolean
  clock: number
  message: string
  updateNotice?: string
  preferredName: string
  dropped: string[]
  droppedSizeLabel: string
  droppedPreview: string
  dragging: boolean
  updateState: UpdateState
  updateInfo?: UpdateInfo
  updateReady?: boolean
  hasUpdate: boolean
  settingsOpen: boolean
  stageDevice?: Device
  stageMode: StageMode
  stageDirection: 'send' | 'receive'
  stageActiveJob?: Job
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
    jobId?: string
    fileName?: string
    totalBytes?: number
    outcomeCount?: number
    expectedCount?: number
    outcomeKind?: string
    errorCode?: string
    canReveal?: boolean
    canRetry?: boolean
  }
  miniJob?: Job
  miniPercent: number
  deviceMeta: (d: Device) => string
  jobPeerName: (job: Job) => string
  canRevealJob: (job: Job) => boolean
  ensureLanCode: (fresh?: boolean) => Promise<boolean>
  issueGrant: (fresh?: boolean) => Promise<ConnectionInvite>
  signIn: (data: Credentials) => Promise<void>
  linkIdentity: (proof: LinkProof) => Promise<void>
  updatePool: (community: boolean) => Promise<void>
  rename: (v: string) => Promise<void>
  logout: () => Promise<void>
  joinWithTicket: (ticket: string) => Promise<boolean>
  connectShort: (code: string, name: string, origin?: string) => Promise<boolean>
  copyClipboard: (id: string) => Promise<boolean>
}>()

const emit = defineEmits<{
  'update:settingsOpen': [value: boolean]
  navChange: [nav: WinNavKey]
  refresh: []
  clearClipboardUnread: []
  openDevice: [device: Device]
  reorderDevice: [fromId: string, toId: string]
  leaveStage: []
  pickFiles: []
  pickFolder: []
  cancelTransfer: []
  stopBatch: [id: string]
  cancelItem: [id: string, index: number]
  retryBatch: [peer: string]
  retryTransfer: []
  revealTransfer: []
  resetTransfer: []
  openMiniJob: []
  discardDrop: []
  editDevice: [device: Device]
  removeDevice: [device: Device]
  sendClipboardText: [text: string]
  sendClipboardImage: [bytes: Uint8Array, dataUrl: string]
  saveClipboard: [id: string]
  removeClipboard: [id: string]
  clearClipboard: []
  clipboardError: [e: unknown]
  cancelJob: [id: string]
  revealJob: [id: string]
  copyJobImage: [id: string]
  copyJobPath: [id: string]
  deleteJob: [id: string]
  requestClearHistory: []
  toggleNetwork: []
  toggleAutoAll: []
  toggleClipboardSync: []
  toggleAutostart: []
  toggleContextMenu: []
  updateShortcut: [value: string]
  pauseShortcut: [paused: boolean]
  toggleAutoUpdate: []
  checkUpdate: []
  openUpdate: []
  openRepo: []
  openInbox: []
  authorize: []
  requestLogout: []
  requestLeaveGroup: []
  resetLocal: []
  notify: [msg: string]
}>()

const { t, te, locale } = useI18n()
const { syncFromActiveCenter } = useServiceConfig()

const transferGroups = computed(() => (props.view?.batches || []).filter(b =>
  b.running || b.items.some(item => item.status === 'cancelled' || item.status === 'failed')))
const otherJobs = computed(() => props.activeJobs.filter(job =>
  job.incoming || !transferGroups.value.some(group => group.id === job.batch?.id && group.peer === job.peer)))
const transferCount = computed(() => otherJobs.value.length + transferGroups.value.reduce(
  (n, b) => n + b.items.filter(i => i.status === 'queued' || i.status === 'sending').length, 0))
const activeNav = ref<WinNavKey>('home')
const initializedLanding = ref(false)
const clipboardSearchOpen = ref(false)
const connecting = ref(false)

const dateGroupLabels: Record<DateGroupKey, string> = {
  today: 'dateToday',
  yesterday: 'dateYesterday',
  earlier: 'dateEarlier',
}

const localName = computed(() => props.view?.me?.trim() || props.preferredName || t('defaultName'))

const account = computed(() => activeCenter(props.view?.center))
const accountProvider = computed(() => accountProviderFor(account.value))
const accountLabel = computed(() => accountLabelFor(account.value, id => t('auth.' + id)))
// Legacy rosters can contain several linked providers. Settings should agree
// with the sidebar even before a fresh roster supplies the login provider.
const settingsAccount = computed(() => {
  const center = account.value
  const provider = accountProvider.value
  if (!center || !provider) return center
  return { ...center, providers: { [provider]: center.providers?.[provider] === true } }
})

const miniTransfer = computed(() => {
  if (!props.miniJob) return undefined
  return {
    label: props.miniJob.name,
    percent: props.miniPercent,
  }
})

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

useMacShortcuts(Boolean(props.mac), {
  enabled: computed(() => Boolean(props.mac && props.view && !props.view.revoked && !props.view.center?.blocked && props.view.joining == null)),
  blocked: computed(() => Boolean(props.modalOpen)),
  canBack: computed(() => Boolean(props.stageDevice)),
  settingsOpen: computed(() => activeNav.value === 'settings'),
  onTab: (key) => selectNav(key),
  onSettings: () => selectNav('settings'),
  onRefresh: () => emit('refresh'),
  onBack: () => emit('leaveStage'),
  onCloseSettings: () => {
    selectNav(props.view?.center || props.devices.length ? 'devices' : 'home')
  },
})

// Set smart initial page once view loads
watch(
  () => [Boolean(props.view), Boolean(account.value), props.devices.length] as const,
  ([loaded, hasCenter, peerCount]) => {
    if (!loaded || initializedLanding.value) return
    initializedLanding.value = true
    if (props.settingsOpen) {
      activeNav.value = 'settings'
    } else if (hasCenter || peerCount > 0) {
      activeNav.value = 'devices'
    } else {
      activeNav.value = 'home'
    }
  },
  { immediate: true },
)

// Keep service config aligned when signed in
watch(
  () => props.view?.center?.url,
  (url) => {
    if (url) syncFromActiveCenter(url)
  },
  { immediate: true },
)

// Sync external tray "Settings" trigger
watch(
  () => props.settingsOpen,
  (open) => {
    if (open) {
      activeNav.value = 'settings'
    } else if (activeNav.value === 'settings') {
      activeNav.value = props.view?.center || props.devices.length ? 'devices' : 'home'
    }
  },
)

// Auto-switch to devices when transfer stage opens or files dropped
watch(
  () => props.stageDevice?.id,
  (peerId) => {
    if (peerId && activeNav.value !== 'devices') {
      activeNav.value = 'devices'
      emit('update:settingsOpen', false)
    }
  },
)

watch(
  () => props.dropped.length,
  (count) => {
    if (count > 0 && activeNav.value !== 'devices') {
      activeNav.value = 'devices'
      emit('update:settingsOpen', false)
    }
  },
)

// Auto-navigate from login -> devices once signed in
watch(
  () => Boolean(account.value),
  (loggedIn, wasLoggedIn) => {
    if (loggedIn && !wasLoggedIn && activeNav.value === 'login') {
      activeNav.value = 'devices'
    }
  },
)

watch(() => Boolean(props.view?.center), (present, previous) => {
  if (previous && !present) selectNav('home')
})

// Auto-navigate to devices when a LAN join succeeds
watch(
  () => props.devices.length,
  (count, prev) => {
    if (count > (prev || 0) && activeNav.value === 'home') {
      activeNav.value = 'devices'
    }
  },
)

function selectNav(next: WinNavKey) {
  if (next !== 'devices' && props.stageDevice) {
    emit('leaveStage')
  }
  activeNav.value = next
  emit('update:settingsOpen', next === 'settings')
  if (next === 'clipboard') {
    emit('clearClipboardUnread')
  }
}

async function handleConnectCode(raw: string) {
  if (connecting.value) return false
  const parsed = parseConnectionCode(raw)
  if (!parsed) {
    emit('notify', t('error.invite'))
    return false
  }

  if (account.value) {
    emit('notify', t('error.bound'))
    return false
  }
  if (props.view?.center?.blocked && parsed.kind !== 'grant' && parsed.kind !== 'short') {
    emit('notify', t('error.removed'))
    return false
  }

  connecting.value = true
  try {
    if (parsed.kind === 'short') return await props.connectShort(parsed.code, localName.value, parsed.url)
    if (parsed.kind === 'grant') {
      await props.signIn({
        op: 'redeem',
        url: parsed.url,
        token: parsed.token,
        name: localName.value,
        remember: true,
      })
      syncFromActiveCenter(parsed.url)
      activeNav.value = 'devices'
      return true
    }
    const ticket = parsed.kind === 'lan' ? parsed.code : parsed.ticket
    return await props.joinWithTicket(ticket)
  } catch (e) {
    const key = typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed'
    const expiredGrant = parsed.kind === 'grant' && (e === 'credentials' || e === 'expired')
    emit('notify', t(expiredGrant ? 'pool.expired' : key))
    return false
  } finally {
    connecting.value = false
  }
}

async function handleSignIn(data: Credentials) {
  await props.signIn(data)
  activeNav.value = 'devices'
}

async function handleBlockedLogout() {
  try {
    await props.logout()
  } catch (e) {
    const key = typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed'
    emit('notify', t(key))
  }
}
</script>

<template>
  <WinShell
    :active="activeNav"
    :mac="mac"
    :clipboard-badge="clipboardUnread"
    :history-badge="transferCount"
    :has-update="hasUpdate"
    :account-label="accountLabel"
    :account-provider="accountProvider"
    :toast="message"
    :update-toast="updateNotice"
    :mini-transfer="activeNav === 'history' || activeNav === 'devices' ? undefined : miniTransfer"
    @select="selectNav"
    @open-mini-transfer="emit('openMiniJob')"
    @open-update-toast="emit('openUpdate')"
  >
    <div v-if="!view" class="win-center-stage">
      <span class="win-muted-copy">{{ t('loading') }}</span>
    </div>

    <!-- Blocked / Revoked / Joining Priority States -->
    <section v-else-if="view.center?.blocked && activeNav !== 'login' && activeNav !== 'home'" class="win-center-stage">
      <span v-if="loggingOut" class="win-muted-copy" role="status">{{ t('signingOut') }}</span>
      <div v-else class="win-state-box win-stagger-1">
        <h2 class="win-state-title">{{ t('revoked') }}</h2>
        <div class="win-state-actions">
          <button type="button" class="win-soft-btn" @click="handleBlockedLogout">
            {{ t('localMode') }}
          </button>
          <button type="button" class="win-pill-cta is-ready" @click="selectNav('login')">
            {{ t('signIn') }}
          </button>
        </div>
      </div>
    </section>

    <section v-else-if="view.revoked" class="win-center-stage">
      <div class="win-state-box win-stagger-1">
        <h2 class="win-state-title">{{ t('revoked') }}</h2>
        <div class="win-state-actions">
          <button type="button" class="win-soft-btn" @click="emit('resetLocal')">
            {{ t('reset') }}
          </button>
          <button type="button" class="win-pill-cta is-ready" @click="selectNav('login')">
            {{ t('signIn') }}
          </button>
        </div>
      </div>
    </section>

    <section v-else-if="view.joining != null" class="win-center-stage">
      <div class="win-state-box win-stagger-1">
        <Artwork />
        <h2 class="win-state-title">{{ view.joining ? t('verify') : t('connecting') }}</h2>
        <strong v-if="view.joining" class="verify-code">{{ view.joining }}</strong>
        <p class="win-muted-copy">{{ t('wait') }}</p>
      </div>
    </section>

    <!-- Primary Views -->
    <WinCodeView
      v-else-if="activeNav === 'home'"
      :key="Number(view.internet)"
      :center="view.center"
      :invite="view.invite"
      :clock="clock"
      :busy="connecting || loggingOut"
      :ensure-lan-code="ensureLanCode"
      :issue-grant="issueGrant"
      :connect="handleConnectCode"
      @leave-blocked="handleBlockedLogout"
      @notify="emit('notify', $event)"
    />

    <WinDevicesView
      v-else-if="activeNav === 'devices'"
      :local-name="localName"
      :devices="devices"
      :device-meta="deviceMeta"
      :can-manage="host"
      :dropped="dropped"
      :dropped-size-label="droppedSizeLabel"
      :dropped-preview="droppedPreview"
      :dragging="dragging"
      :stage-device="stageDevice"
      :stage-mode="stageMode"
      :stage-direction="stageDirection"
      :stage-active-job="stageActiveJob"
      :stage-batch-meta="stageBatchMeta"
      :stage-outcome="stageOutcome"
      @open-code="selectNav('home')"
      @open-device="emit('openDevice', $event)"
      @reorder-device="(fromId, toId) => emit('reorderDevice', fromId, toId)"
      @back="emit('leaveStage')"
      @pick-files="emit('pickFiles')"
      @pick-folder="emit('pickFolder')"
      :batches="view?.batches || []"
      :jobs="activeJobs"
      @cancel-item="(id, index) => emit('cancelItem', id, index)"
      @cancel-transfer="emit('cancelTransfer')"
      @retry-transfer="emit('retryTransfer')"
      @reveal-transfer="emit('revealTransfer')"
      @reset-transfer="emit('resetTransfer')"
      @discard-drop="emit('discardDrop')"
      @edit-device="emit('editDevice', $event)"
      @remove-device="emit('removeDevice', $event)"
      @notify="emit('notify', $event)"
    />

    <section v-else-if="activeNav === 'clipboard'" class="win-scroll win-stagger-1">
      <div class="win-page-head">
        <h1 class="win-page-title">{{ t('navClipboard') }}</h1>
        <div v-if="clipboardItems.length" class="win-head-actions">
          <AppTooltip :content="t('clipboardSearch')">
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
          <button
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
          v-if="recentJobs.length"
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
        :peer-name="devices.find(p => p.id === group.peer)?.name"
        :jobs="activeJobs"
        @cancel-item="(id, index) => emit('cancelItem', id, index)"
        @stop="emit('stopBatch', $event)"
        @retry="emit('retryBatch', $event)"
      />
      <div v-if="otherJobs.length" class="win-history-group">
        <div class="section-bar">
          <span class="section-label">{{ t('activeTransfers') }}</span>
        </div>
        <div class="group-card">
          <TransferCard
            v-for="job in otherJobs"
            :key="job.id"
            :name="job.name"
            :peer-name="jobPeerName(job)"
            :bytes="job.size"
            :done-bytes="job.status === 'hashing' ? job.prepared : job.done"
            :status="job.status"
            :incoming="job.incoming"
            active
            @cancel="emit('cancelJob', job.id)"
          />
        </div>
      </div>

      <template v-if="groupedRecentJobs.length">
        <div v-for="group in groupedRecentJobs" :key="group.key" class="win-history-group">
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
              :can-copy-image="canRevealJob(job) && isDesktopCopyableImage(job.name)"
              :can-copy-path="canRevealJob(job)"
              can-delete
              @reveal="emit('revealJob', job.id)"
              @copy-image="emit('copyJobImage', job.id)"
              @copy-path="emit('copyJobPath', job.id)"
              @remove="emit('deleteJob', job.id)"
            />
          </div>
        </div>
      </template>

      <div v-else-if="!transferGroups.length && !otherJobs.length" class="win-empty-history">
        <span class="win-muted-copy">{{ t('emptyHistory') }}</span>
      </div>
    </section>

    <section v-else-if="activeNav === 'settings'" class="win-scroll win-stagger-1">
      <div class="win-page-head">
        <h1 class="win-page-title">{{ t('navSettings') }}</h1>
      </div>

      <WinServiceCard />

      <DesktopSettings
        desktop
        hide-guest-account-card
        :center="settingsAccount"
        :update-pool="updatePool"
        :link-identity="linkIdentity"
        :me="view.me"
        :id="view.id"
        :host="host"
        :internet="view.internet"
        :auto-all="view.autoAll ?? true"
        :clipboard-sync="view.clipboardSync ?? true"
        :autostart="view.autostart"
        :context-menu="view.contextMenu"
        :can-context-menu="view.canContextMenu"
        :wake-shortcut="view.wakeShortcut"
        :wake-shortcut-active="view.wakeShortcutActive"
        :auto-update="view.autoUpdate ?? true"
        :version="view.version"
        :update-state="updateState"
        :update-info="updateInfo"
        :update-ready="updateReady"
        :inbox="view.inbox"
        :busy="sending"
        :can-leave-group="!view.center && Boolean(view.me) && devices.length > 0"
        :issue="issueGrant"
        :rename="rename"
        :logout="logout"
        @login="selectNav('login')"
        @toggle-network="emit('toggleNetwork')"
        @toggle-auto-all="emit('toggleAutoAll')"
        @toggle-clipboard-sync="emit('toggleClipboardSync')"
        @toggle-autostart="emit('toggleAutostart')"
        @toggle-context-menu="emit('toggleContextMenu')"
        @update-shortcut="emit('updateShortcut', $event)"
        @pause-shortcut="emit('pauseShortcut', $event)"
        @toggle-auto-update="emit('toggleAutoUpdate')"
        @check-update="emit('checkUpdate')"
        @open-update="emit('openUpdate')"
        @open-repo="emit('openRepo')"
        @open-inbox="emit('openInbox')"
        @authorize="emit('authorize')"
        @request-logout="emit('requestLogout')"
        @request-leave-group="emit('requestLeaveGroup')"
      />
    </section>

    <WinLoginView
      v-else-if="activeNav === 'login'"
      :device-name="localName"
      :submit="handleSignIn"
      @open-settings="selectNav('settings')"
    />
  </WinShell>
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
