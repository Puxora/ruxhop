<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ChevronLeft,
  Ellipsis,
  Files,
  Globe,
  Laptop,
  Monitor,
  Plus,
  Search,
  Smartphone,
  X,
} from 'lucide-vue-next'
import type { Device, Job } from '../../desktop'
import type { Batch } from '../../account'
import { useCardReorder } from '../../composables/useCardReorder'
import { highlightDeviceName, useDeviceFilter } from '../../composables/useDeviceFilter'
import AppTooltip from '../AppTooltip.vue'
import DeviceSearchBar from '../DeviceSearchBar.vue'
import TransferBadge from '../TransferBadge.vue'
import BatchActivity from '../BatchActivity.vue'
import TransferStage, { type StageMode } from '../TransferStage.vue'

const props = defineProps<{
  localName: string
  devices: Device[]
  deviceMeta: (d: Device) => string
  canManage: boolean
  dropped: string[]
  droppedSizeLabel: string
  droppedPreview: string
  dragging: boolean
  stageDevice?: Device
  batches: Batch[]
  jobs: Job[]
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
}>()

const emit = defineEmits<{
  openCode: []
  openDevice: [device: Device]
  reorderDevice: [fromId: string, toId: string]
  back: []
  pickFiles: []
  pickFolder: []
  cancelTransfer: []
  cancelItem: [id: string, index: number]
  retryTransfer: []
  revealTransfer: []
  resetTransfer: []
  discardDrop: []
  editDevice: [device: Device]
  removeDevice: [device: Device]
  notify: [msg: string]
}>()

const { t } = useI18n()
const currentBatch = computed(() => props.batches.find(b => b.peer === props.stageDevice?.id))
const menuOpen = ref(false)
const menuRef = ref<HTMLElement | null>(null)
const searchBarRef = ref<{ focus: () => void } | null>(null)

const hasPeers = computed(() => props.devices.length > 0)
const {
  searchOpen,
  query: searchQuery,
  filterMode,
  hasActiveFilter,
  filteredDevices,
  resetFilter,
  closeSearch,
  toggleSearch,
} = useDeviceFilter({
  devices: () => props.devices,
  isOnline: (device) => Boolean(device.online || device.centerOnline),
  active: () => !props.stageDevice,
  onFocusRequest: () => {
    void nextTick(() => searchBarRef.value?.focus())
  },
})

const cardReorder = useCardReorder({
  enabled: () => props.devices.length > 1 && !hasActiveFilter.value,
  onMove: (fromId, toId) => emit('reorderDevice', fromId, toId),
})

function onTileClick(device: Device) {
  if (cardReorder.shouldIgnoreClick()) return
  emit('openDevice', device)
}

function submitSearch() {
  if (filteredDevices.value.length === 1 && filteredDevices.value[0]) {
    emit('openDevice', filteredDevices.value[0])
  }
}

function hardwareIcon(kind?: string) {
  if (kind === 'phone') return Smartphone
  if (kind === 'web') return Globe
  if (kind === 'laptop') return Laptop
  return Monitor
}

function handleDocumentClick(e: MouseEvent) {
  if (!menuOpen.value) return
  if (menuRef.value && !menuRef.value.contains(e.target as Node)) {
    menuOpen.value = false
  }
}

onMounted(() => {
  document.addEventListener('click', handleDocumentClick)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', handleDocumentClick)
})

async function copyPeerId(device: Device) {
  menuOpen.value = false
  try {
    await navigator.clipboard.writeText(device.id)
    emit('notify', t('copied'))
  } catch {
    emit('notify', t('error.failed'))
  }
}

function triggerEdit(device: Device) {
  menuOpen.value = false
  emit('editDevice', device)
}

function triggerRemove(device: Device) {
  menuOpen.value = false
  emit('removeDevice', device)
}
</script>

<template>
  <!-- Push-in Device Transfer Detail View -->
  <section v-if="stageDevice" class="win-device-detail win-push">
    <div class="win-detail-head">
      <div class="win-detail-left">
        <button
          type="button"
          class="win-soft-btn win-back-btn"
          :aria-label="t('back')"
          @click="emit('back')"
        >
          <ChevronLeft />
        </button>

        <div class="win-tile-icon win-detail-icon">
          <component :is="hardwareIcon(stageDevice.kind)" />
        </div>

        <div class="win-detail-meta">
          <div class="win-detail-name">{{ stageDevice.name }}</div>
          <div class="win-detail-sub">
            <span class="win-status-dot" :class="{ 'is-online': stageDevice.online }" />
            <span>{{ deviceMeta(stageDevice) }}</span>
          </div>
        </div>
      </div>

      <div ref="menuRef" class="win-detail-menu-wrap">
        <button
          type="button"
          class="win-soft-btn win-back-btn"
          :aria-label="t('deviceOptions')"
          @click.stop="menuOpen = !menuOpen"
        >
          <Ellipsis />
        </button>

        <div v-if="menuOpen" class="win-menu">
          <button type="button" class="win-menu-item" @click="triggerEdit(stageDevice)">
            {{ t('renameDevice') }}
          </button>
          <button type="button" class="win-menu-item" @click="copyPeerId(stageDevice)">
            {{ t('copyId') }}
          </button>
          <template v-if="canManage">
            <div class="win-menu-sep" />
            <button
              type="button"
              class="win-menu-item is-danger"
              @click="triggerRemove(stageDevice)"
            >
              {{ t('remove') }}
            </button>
          </template>
        </div>
      </div>
    </div>

    <div class="win-detail-stage">
      <BatchActivity
        v-if="stageDirection === 'send' && currentBatch?.running && currentBatch.items.length > 1"
        :batch="currentBatch" :jobs="jobs"
        @stop="emit('cancelTransfer')"
        @cancel-item="(id, index) => emit('cancelItem', id, index)"
      />
      <TransferStage
        v-else
        :peer-name="stageDevice.name"
        :peer-kind="stageDevice.kind"
        :peer-meta="deviceMeta(stageDevice)"
        :peer-online="stageDevice.online"
        :mode="stageMode"
        :incoming="stageDirection === 'receive'"
        :phase="stageActiveJob?.status"
        :file-name="stageActiveJob?.name || stageOutcome?.fileName"
        :done-bytes="stageActiveJob?.status === 'hashing' ? stageActiveJob.prepared : stageActiveJob?.done"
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
        :allow-folder="stageDevice.kind !== 'web'"
        :can-reveal="stageOutcome?.canReveal"
        :can-retry="stageOutcome?.canRetry"
        :drag-active="dragging"
        hide-header
        @back="emit('back')"
        @pick-files="emit('pickFiles')"
        @pick-folder="emit('pickFolder')"
        @cancel="emit('cancelTransfer')"
        @retry="emit('retryTransfer')"
        @reveal="emit('revealTransfer')"
        @reset="emit('resetTransfer')"
      />
    </div>
  </section>

  <!-- 2-Column Spatial Device Grid -->
  <section v-else class="win-scroll">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('navDevices') }}</h1>
      <div v-if="hasPeers" class="win-head-actions">
        <AppTooltip :content="t('deviceSearch')">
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
        <button type="button" class="win-soft-btn win-add-btn" @click="emit('openCode')">
          <Plus />
          <span>{{ t('invite') }}</span>
        </button>
      </div>
    </div>

    <DeviceSearchBar
      v-if="hasPeers"
      ref="searchBarRef"
      :open="searchOpen"
      :query="searchQuery"
      :mode="filterMode"
      @update:query="searchQuery = $event"
      @update:mode="filterMode = $event"
      @submit="submitSearch"
      @close="closeSearch"
    />

    <div v-if="dropped.length" class="win-drop-banner win-stagger-1" :title="droppedPreview">
      <div class="win-drop-lead">
        <Files />
        <span>{{ t('files', { n: dropped.length }) }} · {{ droppedSizeLabel }}</span>
      </div>
      <button
        type="button"
        class="win-icon-ghost is-sm"
        :aria-label="t('cancel')"
        @click="emit('discardDrop')"
      >
        <X />
      </button>
    </div>

    <template v-if="hasPeers">
      <div v-if="!filteredDevices.length" class="win-no-match">
        <span class="win-empty-label">{{ t('deviceNoMatch') }}</span>
        <button type="button" class="win-soft-btn win-reset-filter-btn" @click="resetFilter">
          {{ t('deviceClearSearch') }}
        </button>
      </div>

      <TransitionGroup
        v-else
        tag="div"
        name="win-card-move"
        :css="Boolean(cardReorder.draggingId.value)"
        class="win-device-grid"
        :class="{ 'is-reordering': Boolean(cardReorder.draggingId.value) }"
      >
        <!-- Local Device Tile (fixed slot 0, hidden while filtering to focus target devices) -->
        <div v-if="!hasActiveFilter" key="__local__" class="win-tile">
          <div class="win-tile-top">
            <div class="win-tile-icon is-self">
              <Monitor />
            </div>
            <span class="win-self-pill">{{ t('thisDevice') }}</span>
          </div>
          <div class="win-tile-foot">
            <div class="win-tile-name">{{ localName }}</div>
            <div class="win-tile-sub">
              <span class="win-status-dot is-online" />
              <span>{{ t('online') }}</span>
            </div>
          </div>
        </div>

        <!-- Peer Device Tiles (draggable to reorder when unfiltered) -->
        <button
          v-for="device in filteredDevices"
          :key="device.id"
          :data-reorder-id="device.id"
          type="button"
          class="win-tile is-interactive"
          :class="{
            'is-offline': !device.online && !device.centerOnline,
            'is-dragging': cardReorder.draggingId.value === device.id,
          }"
          @pointerdown="cardReorder.onPointerDown($event, device.id)"
          @click="onTileClick(device)"
        >
          <div class="win-tile-top">
            <div class="win-tile-icon">
              <component :is="hardwareIcon(device.kind)" />
            </div>
            <TransferBadge :peer="device.id" :batch="batches.find(b => b.peer === device.id)" :jobs="jobs" />
          </div>
          <div class="win-tile-foot-row">
            <div class="win-tile-foot">
              <div class="win-tile-name">
                <template v-for="(part, idx) in highlightDeviceName(device.name, searchQuery)" :key="idx">
                  <mark v-if="part.match" class="win-match-mark">{{ part.text }}</mark>
                  <template v-else>{{ part.text }}</template>
                </template>
              </div>
              <div class="win-tile-sub">
                <span
                  class="win-status-dot"
                  :class="{
                    'is-online': device.online && Boolean(device.route),
                    'is-checking': !device.online && !device.centerOnline && device.probing && !device.last,
                  }"
                />
                <span>{{ deviceMeta(device) }}</span>
              </div>
            </div>
            <ArrowRight class="win-tile-arrow" />
          </div>
        </button>
      </TransitionGroup>
    </template>

    <!-- Calm Single Empty State -->
    <template v-else>
      <div class="win-local-strip win-stagger-2">
        <div class="win-tile-icon is-self">
          <Monitor />
        </div>
        <div class="win-tile-foot">
          <div class="win-strip-name-row">
            <span class="win-tile-name">{{ localName }}</span>
            <span class="win-self-pill">{{ t('thisDevice') }}</span>
          </div>
          <div class="win-tile-sub">
            <span class="win-status-dot is-online" />
            <span>{{ t('online') }}</span>
          </div>
        </div>
      </div>

      <div class="win-empty-state win-stagger-3">
        <span class="win-empty-label">{{ t('noOtherDevices') }}</span>
        <button type="button" class="win-pill-cta is-ready win-empty-cta" @click="emit('openCode')">
          <Plus />
          <span>{{ t('invite') }}</span>
        </button>
      </div>
    </template>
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
  padding: 0 13px;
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

.win-drop-banner {
  margin-bottom: 14px;
  padding: 10px 14px;
  border-radius: 14px;
  background: var(--win-accent-soft);
  color: var(--win-accent);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 12.5px;
  font-weight: 500;
}

.win-drop-lead {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.win-drop-lead svg {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
}

.win-tile-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.win-tile-foot-row {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 10px;
}

.win-tile-foot {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.win-tile-name {
  font-size: 14.5px;
  font-weight: 600;
  letter-spacing: -0.015em;
  color: var(--win-ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.win-tile-sub {
  font-size: 12px;
  color: var(--win-ink-2);
  display: flex;
  align-items: center;
  gap: 6px;
}

.win-tile-arrow {
  width: 16px;
  height: 16px;
  color: var(--win-ink-3);
  flex-shrink: 0;
  transition: transform 180ms ease, color 180ms ease;
}

.win-tile.is-interactive:hover .win-tile-arrow {
  transform: translateX(2px);
  color: var(--win-ink);
}

.win-local-strip {
  border-radius: 18px;
  background: var(--win-card);
  padding: 14px 16px;
  display: flex;
  align-items: center;
  gap: 14px;
}

.win-strip-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.win-empty-state {
  padding: 58px 0 24px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
}

.win-empty-label {
  font-size: 14px;
  font-weight: 500;
  color: var(--win-ink-2);
}

.win-empty-cta {
  height: 40px;
  padding: 0 20px;
}

/* Push-in Device Detail */
.win-device-detail {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 6px 36px 24px;
  gap: 16px;
}

.win-detail-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-shrink: 0;
}

.win-detail-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.win-back-btn {
  width: 34px;
  height: 34px;
  padding: 0;
  flex-shrink: 0;
}

.win-back-btn svg {
  width: 16px;
  height: 16px;
}

.win-detail-icon {
  width: 36px;
  height: 36px;
  border-radius: 11px;
}

.win-detail-meta {
  min-width: 0;
}

.win-detail-name {
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.015em;
  color: var(--win-ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.win-detail-sub {
  margin-top: 2px;
  font-size: 12px;
  color: var(--win-ink-2);
  display: flex;
  align-items: center;
  gap: 6px;
}

.win-detail-menu-wrap {
  position: relative;
}

.win-detail-stage {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
</style>
