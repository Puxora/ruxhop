<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ChevronLeft,
  CloudOff,
  Copy,
  Ellipsis,
  Globe,
  Laptop,
  Monitor,
  Pencil,
  Plus,
  Search,
  Smartphone,
  Trash2,
  X,
} from 'lucide-vue-next'
import type { Center } from '../../account'
import type { Member } from '../../web/directory'
import type { SessionRecord } from '../../web/records'
import type { LinkInfo } from '../../utils/links'
import { centerLinkContext } from '../../composables/useServiceConfig'
import { useCardReorder } from '../../composables/useCardReorder'
import { highlightDeviceName, useDeviceFilter } from '../../composables/useDeviceFilter'
import { linkLabel } from '../../utils/links'
import AppTooltip from '../AppTooltip.vue'
import DeviceSearchBar from '../DeviceSearchBar.vue'
import TransferCard from '../TransferCard.vue'
import type { Batch } from '../../account'
import TransferBadge from '../TransferBadge.vue'
import BatchActivity from '../BatchActivity.vue'
import TransferStage, { type StageMode } from '../TransferStage.vue'

const props = defineProps<{
  localDevice?: { id: string; name: string }
  directory?: Center
  expired?: boolean
  restoring?: boolean
  peers: Member[]
  links: Record<string, LinkInfo>
  guestOwner?: string
  guestRemaining?: number
  receivedDownloads: SessionRecord[]
  formatTime: (secs: number) => string
  stageOpen: boolean
  stagePeerId: string
  stagePeerName: string
  stagePeerKind: string
  stagePeerMeta: string
  stagePeerOnline: boolean
  batches: Batch[]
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
}>()

const emit = defineEmits<{
  addDevice: []
  sync: []
  openPeer: [id: string, name: string, kind: string]
  reorderPeer: [fromId: string, toId: string]
  leaveStage: []
  pickFiles: []
  cancelTransfer: []
  cancelItem: [id: string, index: number]
  retryTransfer: []
  saveReceived: [url?: string, all?: boolean]
  resetTransfer: []
  dragOver: []
  dragLeave: []
  dropFiles: [event: DragEvent]
  editPeer: [peer: Member]
  disconnectGuest: []
  removeRecord: [id: string]
  notify: [msg: string]
}>()

const { t } = useI18n()
const currentBatch = computed(() => props.batches.find(b => b.peer === props.stagePeerId))
const menuOpen = ref(false)
const menuRef = ref<HTMLElement>()
const searchBarRef = ref<{ focus: () => void } | null>(null)

const activePeer = computed(() => props.peers.find((p) => p.id === props.stagePeerId))
const canSearchPeers = computed(() => Boolean(props.directory) && props.peers.length > 0)

function isPeerOnline(d: Member): boolean {
  return Boolean(props.links[d.id]) || (Boolean(d.online) && !props.directory?.disconnected)
}

const {
  searchOpen,
  query: searchQuery,
  filterMode,
  hasActiveFilter,
  filteredDevices: filteredPeers,
  resetFilter,
  closeSearch,
  toggleSearch,
} = useDeviceFilter({
  devices: () => (props.directory ? props.peers : []),
  isOnline: isPeerOnline,
  active: () => !props.stageOpen,
  onFocusRequest: () => {
    void nextTick(() => searchBarRef.value?.focus())
  },
})

const peerReorder = useCardReorder({
  enabled: () => Boolean(props.directory) && props.peers.length > 1 && !hasActiveFilter.value,
  onMove: (fromId, toId) => emit('reorderPeer', fromId, toId),
})

function onPeerCardClick(d: Member) {
  if (peerReorder.shouldIgnoreClick()) return
  emit('openPeer', d.id, d.name, d.kind)
}

function submitSearch() {
  if (filteredPeers.value.length === 1 && filteredPeers.value[0]) {
    const peer = filteredPeers.value[0]
    emit('openPeer', peer.id, peer.name, peer.kind)
  }
}

function deviceIcon(kind: string) {
  if (kind === 'phone') return Smartphone
  if (kind === 'web') return Globe
  if (kind === 'laptop') return Laptop
  return Monitor
}

function peerMeta(d: Member): string {
  if (props.links[d.id]) return linkLabel(props.links[d.id], t, centerLinkContext(props.directory))
  return t(props.directory?.disconnected ? 'unknownPresence' : d.online ? 'online' : 'offline')
}

async function copyDeviceId(id: string) {
  menuOpen.value = false
  if (!id) return
  try {
    await navigator.clipboard.writeText(id)
    emit('notify', t('copied'))
  } catch {
    emit('notify', t('copyFailed'))
  }
}

function onEditActive() {
  menuOpen.value = false
  if (activePeer.value) emit('editPeer', activePeer.value)
}

function onDisconnectGuest() {
  menuOpen.value = false
  emit('disconnectGuest')
}

function onDocClick(event: MouseEvent) {
  if (!menuOpen.value) return
  if (menuRef.value && !menuRef.value.contains(event.target as Node)) {
    menuOpen.value = false
  }
}

onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))
</script>

<template>
  <!-- Push-in Device Transfer Stage -->
  <section
    v-if="stageOpen"
    class="win-detail win-push"
    @dragover.prevent="emit('dragOver')"
    @dragleave.self="emit('dragLeave')"
    @drop.prevent="emit('dropFiles', $event)"
  >
    <header class="win-detail-head">
      <div class="win-detail-left">
        <button
          type="button"
          class="win-back-btn"
          :aria-label="t('back')"
          @click="emit('leaveStage')"
        >
          <ChevronLeft />
        </button>

        <div class="win-detail-icon">
          <component :is="deviceIcon(stagePeerKind)" />
        </div>

        <div class="win-detail-title-wrap">
          <h2 class="win-detail-title">{{ stagePeerName || guestOwner }}</h2>
          <div class="win-detail-sub">
            <span class="win-status-dot" :class="{ 'is-online': stagePeerOnline }" />
            <span>{{ stagePeerMeta }}</span>
          </div>
        </div>
      </div>

      <div
        v-if="(activePeer && !directory?.temporary) || (!directory && guestOwner)"
        ref="menuRef"
        class="win-menu-anchor"
      >
        <button
          type="button"
          class="win-icon-ghost"
          :aria-label="t('deviceOptions')"
          @click.stop="menuOpen = !menuOpen"
        >
          <Ellipsis />
        </button>

        <div v-if="menuOpen" class="win-menu" role="menu">
          <template v-if="activePeer">
            <button type="button" class="win-menu-item" role="menuitem" @click="onEditActive">
              <Pencil />
              <span>{{ t('manage') }}</span>
            </button>
            <button
              type="button"
              class="win-menu-item"
              role="menuitem"
              @click="copyDeviceId(activePeer.id)"
            >
              <Copy />
              <span>{{ t('copyId') }}</span>
            </button>
          </template>
          <button
            v-else
            type="button"
            class="win-menu-item is-danger"
            role="menuitem"
            @click="onDisconnectGuest"
          >
            <Trash2 />
            <span>{{ t('disconnect') }}</span>
          </button>
        </div>
      </div>
    </header>

    <div class="win-detail-stage">
      <BatchActivity
        v-if="stageDirection === 'send' && currentBatch?.running && currentBatch.items.length > 1"
        :batch="currentBatch"
        @stop="emit('cancelTransfer')"
        @cancel-item="(id, index) => emit('cancelItem', id, index)"
      />
      <TransferStage
        v-else
        hide-header
        :peer-name="stagePeerName || guestOwner || ''"
        :peer-kind="stagePeerKind"
        :peer-meta="stagePeerMeta"
        :peer-online="stagePeerOnline"
        :mode="stageMode"
        :incoming="stageDirection === 'receive'"
        :phase="stagePhase"
        :file-name="stageFileName"
        :done-bytes="stageDoneBytes"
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
        :can-retry="stageOutcome?.canRetry"
        :drag-active="dragActive"
        @back="emit('leaveStage')"
        @pick-files="emit('pickFiles')"
        @cancel="emit('cancelTransfer')"
        @retry="emit('retryTransfer')"
        @save="emit('saveReceived', stageOutcome?.downloadUrl, saveAll)"
        @reset="emit('resetTransfer')"
      />
    </div>
  </section>

  <!-- Devices Grid -->
  <section v-else class="win-scroll">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('navDevices') }}</h1>
      <div class="win-head-actions">
        <AppTooltip v-if="canSearchPeers" :content="t('deviceSearch')">
          <button
            type="button"
            class="win-soft-btn win-search-toggle"
            :class="{ 'is-active': searchOpen }"
            :aria-label="t('deviceSearch')"
            :aria-pressed="searchOpen"
            @click="toggleSearch"
          >
            <Search />
          </button>
        </AppTooltip>
        <button type="button" class="win-soft-btn win-add-btn" @click="emit('addDevice')">
          <Plus />
          <span>{{ t('invite') }}</span>
        </button>
      </div>
    </div>

    <DeviceSearchBar
      v-if="canSearchPeers"
      ref="searchBarRef"
      :open="searchOpen"
      :query="searchQuery"
      :mode="filterMode"
      @update:query="searchQuery = $event"
      @update:mode="filterMode = $event"
      @submit="submitSearch"
      @close="closeSearch"
    />

    <div v-if="directory?.temporary" class="win-banner is-warn win-stagger-1">
      <span>{{ t('temporaryMode') }}</span>
    </div>

    <button
      v-if="directory && !restoring && (directory.disconnected || expired)"
      type="button"
      class="win-banner is-notice win-stagger-1"
      @click="emit('sync')"
    >
      <CloudOff />
      <span class="win-banner-copy">{{ t(expired ? 'leaseExpired' : 'cached') }}</span>
      <span class="win-banner-action">{{ t('retry') }}</span>
    </button>

    <div v-if="canSearchPeers && hasActiveFilter && !filteredPeers.length" class="win-no-match">
      <span class="win-empty-copy">{{ t('deviceNoMatch') }}</span>
      <button type="button" class="win-soft-btn win-reset-filter-btn" @click="resetFilter">
        {{ t('deviceClearSearch') }}
      </button>
    </div>

    <TransitionGroup
      v-else
      tag="div"
      name="win-card-move"
      :css="Boolean(peerReorder.draggingId.value)"
      class="win-device-grid web-device-grid"
      :class="{ 'is-reordering': Boolean(peerReorder.draggingId.value) }"
    >
      <!-- Local Browser Device Card (hidden while filtering to focus target devices) -->
      <div
        v-if="localDevice && !hasActiveFilter"
        key="__local__"
        class="win-device-card is-self"
        role="button"
        tabindex="0"
        @click="copyDeviceId(localDevice.id)"
        @keydown.enter="copyDeviceId(localDevice.id)"
      >
        <div class="win-device-card-top">
          <div class="win-device-icon is-self">
            <Globe />
          </div>
          <span class="win-self-pill">{{ t('clipboardSelf') }}</span>
        </div>
        <div class="win-device-name">{{ localDevice.name }}</div>
        <div class="win-device-meta">
          <span class="win-device-sub">
            <span class="win-status-dot is-online" />
            <span>{{ directory ? `${t('online')} · ${t('wan')}` : `${t('online')} · ${t('guestTitle')}` }}</span>
          </span>
        </div>
      </div>

      <!-- Account Peer Cards (draggable to reorder when unfiltered) -->
      <template v-if="directory">
        <button
          v-for="d in filteredPeers"
          :key="d.id"
          :data-reorder-id="d.id"
          type="button"
          class="win-device-card"
          :class="{
            'is-offline': !isPeerOnline(d),
            'is-dragging': peerReorder.draggingId.value === d.id,
          }"
          @pointerdown="peerReorder.onPointerDown($event, d.id)"
          @click="onPeerCardClick(d)"
        >
          <div class="win-device-card-top">
            <div class="win-device-icon">
              <component :is="deviceIcon(d.kind)" />
            </div>
            <TransferBadge :peer="d.id" :batch="batches.find(b => b.peer === d.id)" />
          </div>
          <div class="win-device-name">
            <template v-for="(part, idx) in highlightDeviceName(d.name, searchQuery)" :key="idx">
              <mark v-if="part.match" class="win-match-mark">{{ part.text }}</mark>
              <template v-else>{{ part.text }}</template>
            </template>
          </div>
          <div class="win-device-meta">
            <span class="win-device-sub">
              <span class="win-status-dot" :class="{ 'is-online': isPeerOnline(d) }" />
              <span>{{ peerMeta(d) }}</span>
            </span>
            <ArrowRight class="win-device-arrow" />
          </div>
        </button>
      </template>

      <!-- Active Guest Host Card -->
      <div v-else-if="guestOwner" key="__guest__" class="win-device-card web-guest-card">
        <div class="win-device-card-top">
          <button
            type="button"
            class="web-guest-open-icon"
            @click="emit('openPeer', '', guestOwner, 'desktop')"
          >
            <div class="win-device-icon">
              <Monitor />
            </div>
          </button>
          <button
            type="button"
            class="win-icon-ghost is-sm"
            :aria-label="t('disconnect')"
            :title="t('disconnect')"
            @click="emit('disconnectGuest')"
          >
            <X />
          </button>
        </div>
        <button
          type="button"
          class="web-guest-body"
          @click="emit('openPeer', '', guestOwner, 'desktop')"
        >
          <div class="win-device-name">{{ guestOwner }}</div>
          <div class="win-device-meta">
            <span class="win-device-sub">
              <span class="win-status-dot is-online" />
              <span>{{ t('until', { n: guestRemaining ?? 60 }) }}</span>
            </span>
            <ArrowRight class="win-device-arrow" />
          </div>
        </button>
      </div>
    </TransitionGroup>

    <div v-if="!peers.length && !guestOwner" class="win-empty-peers win-stagger-1">
      <span class="win-empty-copy">{{ t('noOtherDevices') }}</span>
    </div>

    <!-- Received Downloads -->
    <div v-if="receivedDownloads.length" class="web-downloads-group win-stagger-1">
      <div class="section-bar">
        <span class="section-label">{{ t('receivedDirection') }}</span>
      </div>
      <div class="group-card">
        <TransferCard
          v-for="rec in receivedDownloads"
          :key="rec.id"
          :name="rec.name"
          :peer-name="rec.peerName"
          :bytes="rec.size"
          :time-label="formatTime(rec.time)"
          :status="rec.status"
          :download-url="rec.url"
          incoming
          can-delete
          @save="emit('saveReceived', rec.url, false)"
          @remove="emit('removeRecord', rec.id)"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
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

.win-add-btn {
  height: 32px;
  padding: 0 12px;
  font-size: 12.5px;
  gap: 5px;
}

.win-add-btn svg {
  width: 14px;
  height: 14px;
}

.win-no-match {
  padding: 48px 12px 24px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
}

.win-reset-filter-btn {
  height: 32px;
  padding: 0 14px;
  font-size: 12.5px;
}

.win-match-mark {
  background: var(--win-accent-soft);
  color: var(--win-accent);
  border-radius: 4px;
  padding: 0 2px;
}

.win-banner {
  width: 100%;
  margin-bottom: 14px;
  padding: 11px 14px;
  border: none;
  border-radius: 14px;
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12.5px;
  text-align: left;
  cursor: pointer;
}

.win-banner.is-warn {
  background: var(--warning-soft);
  color: var(--warning);
  cursor: default;
}

.win-banner.is-notice {
  background: var(--win-soft);
  color: var(--win-ink-2);
}

.win-banner svg {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}

.win-banner-copy {
  flex: 1;
  min-width: 0;
}

.win-banner-action {
  font-weight: 600;
  color: var(--win-ink);
}

.win-device-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}

.win-device-card {
  position: relative;
  text-align: left;
  padding: 16px 18px;
  border: 1px solid var(--win-line);
  border-radius: 18px;
  background: var(--win-card);
  color: var(--win-ink);
  cursor: pointer;
  display: flex;
  flex-direction: column;
  transition:
    background 160ms ease,
    border-color 160ms ease,
    box-shadow 180ms ease,
    transform 160ms ease;
}

.win-device-card:hover {
  background: var(--win-card-hover);
  box-shadow: var(--win-slider-shadow);
  transform: translateY(-1px);
}

.win-device-card.is-self {
  background: var(--win-card);
}

.win-device-card.is-offline {
  opacity: 0.66;
}

.win-device-card-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 14px;
}

.win-device-icon {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--win-soft);
  color: var(--win-ink);
  display: grid;
  place-items: center;
}

.win-device-icon.is-self {
  background: var(--win-accent-soft);
  color: var(--win-accent);
}

.win-device-icon svg {
  width: 18px;
  height: 18px;
}

.win-self-pill {
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--win-accent-soft);
  color: var(--win-accent);
  font-size: 11px;
  font-weight: 600;
}

.win-device-name {
  font-size: 14px;
  font-weight: 600;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.win-device-meta {
  margin-top: 4px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--win-ink-3);
}

.win-device-sub {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.win-device-arrow {
  width: 14px;
  height: 14px;
  color: var(--win-ink-3);
  flex-shrink: 0;
  transition: transform 150ms ease, color 150ms ease;
}

.win-device-card:hover .win-device-arrow {
  transform: translateX(3px);
  color: var(--win-ink);
}

.web-guest-card {
  cursor: default;
}

.web-guest-open-icon,
.web-guest-body {
  padding: 0;
  border: none;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.web-guest-body {
  width: 100%;
}

.win-empty-peers {
  margin-top: 28px;
  text-align: center;
}

.win-empty-copy {
  font-size: 13px;
  color: var(--win-ink-3);
}

.web-downloads-group {
  margin-top: 20px;
}

/* Push-in Transfer Detail */
.win-detail {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 0 24px 12px;
}

.win-detail-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 12px;
  flex-shrink: 0;
}

.win-detail-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.win-back-btn {
  width: 32px;
  height: 32px;
  border: none;
  border-radius: 50%;
  background: var(--win-soft);
  color: var(--win-ink-2);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
}

.win-back-btn:hover {
  background: var(--win-soft-hover);
  color: var(--win-ink);
}

.win-back-btn svg {
  width: 17px;
  height: 17px;
}

.win-detail-icon {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--win-soft);
  color: var(--win-ink);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.win-detail-icon svg {
  width: 17px;
  height: 17px;
}

.win-detail-title-wrap {
  min-width: 0;
}

.win-detail-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.win-detail-sub {
  margin-top: 2px;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--win-ink-3);
}

.win-menu-anchor {
  position: relative;
}

.win-detail-stage {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

@media (max-width: 640px) {
  .win-device-grid {
    grid-template-columns: 1fr;
    gap: 10px;
  }

  .win-detail {
    padding: 0 16px 12px;
  }
}
</style>
