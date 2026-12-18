<script setup lang="ts">
import { computed, ref, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  AlertCircle,
  ArrowDownLeft,
  ArrowUpRight,
  Check,
  Download,
  FilePlus2,
  FolderPlus,
  FolderOpen,
  RefreshCw,
  UploadCloud,
  X,
} from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { startWindowDrag } from '../chrome'
import { size as formatSize } from '../i18n'
import { createSpeedTracker } from '../speed'

export type StageMode = 'idle' | 'active' | 'done' | 'failed' | 'cancelled' | 'denied'

const RING_RADIUS = 88
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS

const props = defineProps<{
  peerName: string
  peerKind?: string
  peerMeta?: string
  peerOnline?: boolean
  mode: StageMode
  incoming?: boolean
  phase?: string
  fileName?: string
  doneBytes?: number
  totalBytes?: number
  batchId?: string
  batchKind?: string
  batchDoneBytes?: number
  batchTotalBytes?: number
  itemIndex?: number
  itemCount?: number
  outcomeCount?: number
  expectedCount?: number
  outcomeKind?: string
  errorCode?: string
  allowFolder?: boolean
  canReveal?: boolean
  canRetry?: boolean
  downloadUrl?: string
  saveAll?: boolean
  dragActive?: boolean
  hideHeader?: boolean
}>()

const emit = defineEmits<{
  back: []
  pickFiles: []
  pickFolder: []
  cancel: []
  retry: []
  reveal: []
  save: []
  reset: []
}>()

const { t, te } = useI18n()
const confirmStop = ref(false)
const tracker = createSpeedTracker()
const speedText = ref('')
const etaSeconds = ref<number | null>(null)

const isCancelled = computed(() => props.mode === 'cancelled')
const isError = computed(() => props.mode === 'failed' || props.mode === 'denied')
const isProblem = computed(() => isError.value || isCancelled.value)
const isActive = computed(() => props.mode === 'active')
const batchCount = computed(() => Math.max(1, props.itemCount || 1))
const isMultiBatch = computed(() => batchCount.value > 1)
const displayDoneBytes = computed(() =>
  isMultiBatch.value && (props.batchTotalBytes || 0) > 0
    ? props.batchDoneBytes || 0
    : props.doneBytes || 0,
)
const displayTotalBytes = computed(() =>
  isMultiBatch.value && (props.batchTotalBytes || 0) > 0
    ? props.batchTotalBytes || 0
    : props.totalBytes || 0,
)
const isDataTransferring = computed(
  () =>
    isActive.value &&
    (props.phase === 'sending' ||
      props.phase === 'receiving' ||
      (props.phase === 'hashing' && displayTotalBytes.value > 0) ||
      (isMultiBatch.value && displayDoneBytes.value > 0)),
)
const isIndeterminate = computed(() => isActive.value && !isDataTransferring.value)

const percent = computed(() => {
  if (!isActive.value) return 0
  const total = displayTotalBytes.value || 1
  return Math.min(100, Math.max(0, Math.round((displayDoneBytes.value / total) * 100)))
})

const progressOffset = computed(() => {
  if (props.mode === 'done') return 0
  if (isDataTransferring.value) {
    return RING_CIRCUMFERENCE * (1 - percent.value / 100)
  }
  return RING_CIRCUMFERENCE
})

watch(
  () =>
    [
      props.mode,
      props.fileName,
      props.phase,
      props.batchId,
      isMultiBatch.value,
      displayDoneBytes.value,
      displayTotalBytes.value,
    ] as const,
  ([mode, fileName, phase, batchId, multi, done, total]) => {
    if (mode !== 'active') {
      confirmStop.value = false
      tracker.reset()
      speedText.value = ''
      etaSeconds.value = null
      return
    }
    if (phase === 'sending' || phase === 'receiving') {
      const key = multi ? `batch:${batchId || batchCount.value}:${total}` : `${fileName || ''}:${total}`
      const stats = tracker.update(key, done, total)
      if (stats.speedText || !multi) {
        speedText.value = stats.speedText
        etaSeconds.value = stats.etaSeconds
      }
    } else if (!multi) {
      tracker.reset()
      speedText.value = ''
      etaSeconds.value = null
    }
  },
  { immediate: true },
)

const deviceType = computed<'phone' | 'web' | 'desktop'>(() => {
  if (props.peerKind === 'phone') return 'phone'
  if (props.peerKind === 'web') return 'web'
  return 'desktop'
})

const pillState = computed(() => {
  if (props.mode === 'done') return 'is-done'
  if (isCancelled.value) return 'is-muted'
  if (isError.value) return 'is-danger'
  return 'is-active'
})

const pillLabel = computed(() => {
  const count = batchCount.value
  const isImage = props.batchKind === 'image'
  if (props.mode === 'active') {
    if (count > 1) {
      if (props.incoming) {
        return t(isImage ? 'stageReceivingImages' : 'stageReceivingCount', { n: count })
      }
      return t(isImage ? 'stageSendingImages' : 'stageSendingCount', { n: count })
    }
    if (
      props.phase === 'hashing' ||
      props.phase === 'connecting' ||
      props.phase === 'waiting' ||
      props.phase === 'verifying' ||
      props.phase === 'packing'
    ) {
      return t('status.' + props.phase)
    }
    if (props.incoming) {
      return t(isImage ? 'stageReceivingImages' : 'stageReceivingCount', { n: 1 })
    }
    return t(isImage ? 'stageSendingImages' : 'stageSendingCount', { n: 1 })
  }
  if (props.mode === 'done') {
    const doneCount = props.outcomeCount || 1
    if (doneCount > 1) {
      const doneImage = props.outcomeKind === 'image'
      if (props.incoming) {
        return t(doneImage ? 'stageReceiveImagesDone' : 'stageReceiveFilesDone', { n: doneCount })
      }
      return t(doneImage ? 'stageSendImagesDone' : 'stageSendFilesDone', { n: doneCount })
    }
    return t(props.incoming ? 'stageReceiveDone' : 'stageSendDone')
  }
  if (props.mode === 'denied') return t('stageDenied')
  if (props.mode === 'cancelled') return t('stageCancelled')
  return t(props.incoming ? 'stageReceiveFailed' : 'stageSendFailed')
})

const etaText = computed(() => {
  if (etaSeconds.value === null) return ''
  if (etaSeconds.value <= 1) return t('etaAlmost')
  if (etaSeconds.value < 60) return t('etaSeconds', { n: etaSeconds.value })
  return t('etaMinutes', { n: Math.ceil(etaSeconds.value / 60) })
})

const phaseLabel = computed(() => t('status.' + (props.phase || 'connecting')))

const telemetryTitle = computed(() => props.fileName || phaseLabel.value)

const hasSpeed = computed(() => isDataTransferring.value && Boolean(speedText.value))

const telemetryPhaseLabel = computed(() => {
  if (!props.fileName) return ''
  return phaseLabel.value === pillLabel.value ? '' : phaseLabel.value
})

const bytesProgressText = computed(() => {
  if (!displayTotalBytes.value || displayTotalBytes.value <= 0) return ''
  return `${formatSize(displayDoneBytes.value)} / ${formatSize(displayTotalBytes.value)}`
})

const showTelemetryFooter = computed(() =>
  Boolean(hasSpeed.value || telemetryPhaseLabel.value || bytesProgressText.value),
)

const refusalMessage = computed(() => {
  const key = props.errorCode
  return key && ['notAllowed', 'receiveOff', 'manualOnly', 'declined', 'noResponse', 'tooLarge', 'noSpace'].includes(key)
    ? t(key)
    : t('transferDenied')
})

const outcomeMessage = computed(() => {
  if (props.expectedCount && props.outcomeCount && props.outcomeCount < props.expectedCount) {
    const partial = t(props.incoming ? 'partialReceive' : 'batchResult', {
      ok: props.outcomeCount, n: props.expectedCount,
    })
    return props.mode === 'denied' ? `${partial} · ${refusalMessage.value}` : partial
  }
  if (props.mode === 'done') {
    if ((props.outcomeCount || 1) > 1) {
      const total = props.totalBytes ? formatSize(props.totalBytes) : ''
      if (props.incoming) {
        if (props.canReveal) {
          return total ? `${t('savedToInbox')} · ${total}` : t('savedToInbox')
        }
        return total || props.fileName || t('savedToInbox')
      }
      const summary = t('batchResult', { ok: props.outcomeCount, n: props.outcomeCount })
      return total ? `${summary} · ${total}` : summary
    }
    if (props.fileName) {
      return props.totalBytes
        ? `${props.fileName} · ${formatSize(props.totalBytes)}`
        : props.fileName
    }
    return t('savedToInbox')
  }
  if (props.mode === 'denied') return refusalMessage.value
  if (props.mode === 'cancelled') {
    return props.errorCode === 'cancelledHere' ? '' : t('peerCancelled')
  }
  if (props.errorCode === 'offline') return t('transferOffline')
  if (props.errorCode && te('error.' + props.errorCode)) {
    return t('error.' + props.errorCode)
  }
  return t('error.failed')
})

interface DropAction {
  key: 'files' | 'folder'
  label: string
  icon: Component
  primary?: boolean
  onClick: () => void
}

const dropActions = computed<DropAction[]>(() => {
  const list: DropAction[] = [
    {
      key: 'files',
      label: t('chooseFiles'),
      icon: FilePlus2,
      primary: true,
      onClick: () => emit('pickFiles'),
    },
  ]
  if (props.allowFolder) {
    list.push({
      key: 'folder',
      label: t('chooseFolder'),
      icon: FolderPlus,
      onClick: () => emit('pickFolder'),
    })
  }
  return list
})

function handleConfirmStop() {
  confirmStop.value = false
  emit('cancel')
}
</script>

<template>
  <section class="stage-root" :class="{ 'is-embedded': hideHeader }">
    <div class="stage-body">
      <header v-if="!hideHeader" class="stage-head window-drag-region" @mousedown="startWindowDrag">
        <AppTooltip :content="peerName" only-when-truncated>
          <h1 class="stage-peer">{{ peerName }}</h1>
        </AppTooltip>
        <div v-if="peerMeta" class="stage-peer-meta">
          <span class="stage-meta-dot" :class="{ 'is-online': peerOnline }" />
          <span>{{ peerMeta }}</span>
        </div>
      </header>

      <div class="stage-visual">
        <div
          class="halo-arena"
          :class="{
            'is-idle': mode === 'idle',
            'is-active': isActive,
            'is-done': mode === 'done',
            'is-danger': isProblem,
            'is-drag': dragActive && mode === 'idle',
          }"
        >
          <!-- Ambient ready/active concentric signal pulses -->
          <span v-if="mode === 'idle' || isActive" class="signal-wave" aria-hidden="true" />
          <span
            v-if="mode === 'idle' || isActive"
            class="signal-wave is-delayed"
            aria-hidden="true"
          />

          <!-- Precision SVG Circular Progress Ring -->
          <svg class="progress-ring" viewBox="0 0 200 200" aria-hidden="true">
            <circle class="ring-track" cx="100" cy="100" :r="RING_RADIUS" />
            <circle
              v-if="isIndeterminate"
              class="ring-arc is-indeterminate"
              cx="100"
              cy="100"
              :r="RING_RADIUS"
              :stroke-dasharray="`${RING_CIRCUMFERENCE * 0.24} ${RING_CIRCUMFERENCE}`"
            />
            <circle
              v-else-if="isDataTransferring || mode === 'done'"
              class="ring-arc"
              :class="{ 'is-done': mode === 'done' }"
              cx="100"
              cy="100"
              :r="RING_RADIUS"
              :stroke-dasharray="RING_CIRCUMFERENCE"
              :stroke-dashoffset="progressOffset"
            />
            <circle
              v-else-if="isProblem"
              class="ring-arc"
              :class="isCancelled ? 'is-muted' : 'is-danger'"
              cx="100"
              cy="100"
              :r="RING_RADIUS"
              :stroke-dasharray="RING_CIRCUMFERENCE"
              stroke-dashoffset="0"
            />
          </svg>

          <div class="halo-core">
            <div
              class="silhouette-wrap"
              :class="{
                'is-active': isActive,
                'is-done': mode === 'done',
                'is-muted': isCancelled,
                'is-danger': isError,
              }"
            >
              <!-- Phone silhouette -->
              <svg
                v-if="deviceType === 'phone'"
                class="silhouette-svg"
                viewBox="0 0 88 124"
                fill="none"
                aria-hidden="true"
              >
                <rect
                  x="14"
                  y="6"
                  width="60"
                  height="112"
                  rx="14"
                  stroke="currentColor"
                  stroke-width="2.4"
                />
                <line
                  x1="36"
                  y1="15"
                  x2="52"
                  y2="15"
                  stroke="currentColor"
                  stroke-width="2.2"
                  stroke-linecap="round"
                />
              </svg>

              <!-- Web browser silhouette -->
              <svg
                v-else-if="deviceType === 'web'"
                class="silhouette-svg is-wide"
                viewBox="0 0 124 96"
                fill="none"
                aria-hidden="true"
              >
                <rect
                  x="10"
                  y="12"
                  width="104"
                  height="72"
                  rx="12"
                  stroke="currentColor"
                  stroke-width="2.4"
                />
                <line
                  x1="11"
                  y1="28"
                  x2="113"
                  y2="28"
                  stroke="currentColor"
                  stroke-width="2"
                />
                <circle cx="22" cy="20" r="2" fill="currentColor" />
                <circle cx="30" cy="20" r="2" fill="currentColor" />
              </svg>

              <!-- Desktop monitor silhouette -->
              <svg
                v-else
                class="silhouette-svg is-wide"
                viewBox="0 0 128 104"
                fill="none"
                aria-hidden="true"
              >
                <rect
                  x="10"
                  y="10"
                  width="108"
                  height="72"
                  rx="12"
                  stroke="currentColor"
                  stroke-width="2.4"
                />
                <line
                  x1="50"
                  y1="82"
                  x2="46"
                  y2="94"
                  stroke="currentColor"
                  stroke-width="2.4"
                  stroke-linecap="round"
                />
                <line
                  x1="78"
                  y1="82"
                  x2="82"
                  y2="94"
                  stroke="currentColor"
                  stroke-width="2.4"
                  stroke-linecap="round"
                />
                <line
                  x1="38"
                  y1="94"
                  x2="90"
                  y2="94"
                  stroke="currentColor"
                  stroke-width="2.4"
                  stroke-linecap="round"
                />
              </svg>

              <span v-if="isDataTransferring" class="stage-percent">{{ percent }}%</span>
              <span v-else-if="isIndeterminate" class="stage-loading-dots" aria-hidden="true">
                <i /><i /><i />
              </span>
              <span v-else-if="mode === 'done'" class="stage-badge-icon is-done">
                <Check />
              </span>
              <span v-else-if="isCancelled" class="stage-badge-icon is-muted">
                <X />
              </span>
              <span v-else-if="isError" class="stage-badge-icon is-danger">
                <AlertCircle />
              </span>
            </div>
          </div>
        </div>

        <div v-if="mode !== 'idle'" class="stage-pill" :class="pillState">
          <span class="stage-pill-dot" :class="{ 'is-pulsing': isActive }" />
          <span>{{ pillLabel }}</span>
        </div>
      </div>

      <div class="stage-bottom">
        <!-- Idle: Cohesive Architectural Drop Zone -->
        <template v-if="mode === 'idle'">
          <div
            class="drop-zone"
            :class="{ 'is-drag': dragActive }"
            @click.self="emit('pickFiles')"
          >
            <div class="drop-zone-lead" @click="emit('pickFiles')">
              <UploadCloud class="drop-zone-icon" />
              <span>{{ t(allowFolder ? 'stageDropPrompt' : 'stageDropFilesOnly') }}</span>
            </div>

            <div class="drop-zone-actions" :class="{ 'is-single': dropActions.length === 1 }">
              <button
                v-for="action in dropActions"
                :key="action.key"
                type="button"
                class="drop-action-btn"
                :class="action.primary ? 'is-primary' : 'is-neutral'"
                @click="action.onClick"
              >
                <component :is="action.icon" />
                <span>{{ action.label }}</span>
              </button>
            </div>
          </div>
        </template>

        <!-- Active: Structured File Telemetry Card -->
        <template v-else-if="mode === 'active'">
          <div class="stage-telemetry">
            <div class="telemetry-head">
              <span class="telemetry-badge" aria-hidden="true">
                <component :is="incoming ? ArrowDownLeft : ArrowUpRight" />
              </span>

              <div class="telemetry-title-wrap">
                <AppTooltip :content="telemetryTitle" only-when-truncated block>
                  <span class="telemetry-file">{{ telemetryTitle }}</span>
                </AppTooltip>
              </div>

              <span v-if="isMultiBatch" class="telemetry-count">
                {{ Math.min(props.itemIndex || 1, batchCount) }} / {{ batchCount }}
              </span>

              <AppTooltip :content="t('stopTransfer')">
                <button
                  type="button"
                  class="icon-btn is-danger telemetry-stop"
                  :aria-label="t('stopTransfer')"
                  @click="confirmStop = true"
                >
                  <X />
                </button>
              </AppTooltip>
            </div>

            <div v-if="showTelemetryFooter" class="telemetry-footer">
              <div class="telemetry-rate">
                <template v-if="hasSpeed">
                  <span class="telemetry-speed">{{ speedText }}</span>
                  <template v-if="etaText">
                    <span class="telemetry-sep" aria-hidden="true">·</span>
                    <span class="telemetry-eta">{{ etaText }}</span>
                  </template>
                </template>
                <span v-else-if="telemetryPhaseLabel" class="telemetry-phase">
                  {{ telemetryPhaseLabel }}
                </span>
              </div>

              <span v-if="bytesProgressText" class="telemetry-size">
                {{ bytesProgressText }}
              </span>
            </div>
          </div>
        </template>

        <!-- Outcome: Result Summary + Clear Primary/Secondary Actions -->
        <template v-else>
          <div v-if="outcomeMessage" class="stage-summary">
            <AppTooltip :content="outcomeMessage" only-when-truncated block>
              <span class="summary-text">{{ outcomeMessage }}</span>
            </AppTooltip>
          </div>

          <div class="stage-outcome-actions">
            <button
              v-if="mode === 'done' && canReveal"
              type="button"
              class="btn btn-secondary"
              @click="emit('reveal')"
            >
              <FolderOpen />{{ t('reveal') }}
            </button>

            <button
              v-else-if="mode === 'done' && downloadUrl"
              type="button"
              class="btn btn-soft"
              @click="emit('save')"
            >
              <Download />{{ t(saveAll ? 'saveAll' : 'download') }}
            </button>

            <button
              v-if="isProblem && canRetry"
              type="button"
              class="btn btn-primary"
              @click="emit('retry')"
            >
              <RefreshCw />{{ t('retry') }}
            </button>

            <button
              type="button"
              class="btn"
              :class="mode === 'done' || !canRetry ? 'btn-primary' : 'btn-secondary'"
              @click="emit('reset')"
            >
              {{ t(mode === 'done' ? 'sendMore' : 'chooseOtherFiles') }}
            </button>
          </div>
        </template>
      </div>
    </div>

    <!-- Bottom Slide-Up Stop Confirmation Drawer -->
    <Transition name="drawer">
      <div v-if="confirmStop" class="drawer-backdrop" @click.self="confirmStop = false">
        <div class="stop-drawer" role="dialog" aria-modal="true">
          <p class="stop-drawer-title">
            {{ t(incoming ? 'stopReceivingPrompt' : 'stopSendingPrompt') }}
          </p>
          <div class="stop-drawer-actions">
            <button type="button" class="btn btn-secondary" @click="handleConfirmStop">
              {{ t('stopAction') }}
            </button>
            <button type="button" class="btn btn-primary" @click="confirmStop = false">
              {{ t(incoming ? 'continueReceiving' : 'continueSending') }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </section>
</template>

<style scoped>
.stage-root {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--surface);
  overflow: hidden;
  animation: stage-enter 0.24s cubic-bezier(0.22, 1, 0.36, 1);
}

.stage-body {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  padding: 10px var(--pad) 22px;
  gap: 12px;
  overflow-y: auto;
}

.stage-root.is-embedded {
  background: transparent;
}

.stage-root.is-embedded .stage-body {
  padding: 4px 0 8px;
  justify-content: center;
  gap: 22px;
  overflow-y: hidden;
}

.stage-root.is-embedded .stage-visual {
  margin: 0;
  padding-bottom: 0;
}

.stage-root.is-embedded .halo-arena {
  width: clamp(148px, 30vh, 184px);
  height: clamp(148px, 30vh, 184px);
}

.stage-head {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  max-width: 100%;
  padding: 0 8px;
}

.stage-peer {
  margin: 0;
  max-width: 100%;
  font-size: clamp(19px, 4.8vw, 22px);
  font-weight: 600;
  letter-spacing: -0.025em;
  color: var(--ink);
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stage-peer-meta {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
}

.stage-meta-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted);
  opacity: 0.55;
}

.stage-meta-dot.is-online {
  background: var(--success-dot);
  opacity: 1;
}

/* Center Halo Arena */
.stage-visual {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  margin: auto 0;
  padding-bottom: 4px;
}

.halo-arena {
  position: relative;
  width: clamp(198px, 46vmin, 232px);
  height: clamp(198px, 46vmin, 232px);
  display: grid;
  place-items: center;
  transition: transform 0.26s cubic-bezier(0.22, 1, 0.36, 1);
}

.halo-arena.is-drag {
  transform: scale(1.03);
}

.signal-wave {
  position: absolute;
  inset: 14px;
  border-radius: 50%;
  background: radial-gradient(circle, transparent 58%, var(--stage-halo-outer) 100%);
  border: 1.5px solid var(--stage-halo-mid);
  pointer-events: none;
  animation: radar-ripple 2.6s cubic-bezier(0.2, 0.72, 0.3, 1) infinite;
}

.signal-wave.is-delayed {
  animation-delay: 1.3s;
}

.halo-arena.is-active .signal-wave {
  animation-duration: 1.8s;
}

.halo-arena.is-active .signal-wave.is-delayed {
  animation-delay: 0.9s;
}

.halo-arena.is-drag .signal-wave {
  animation-duration: 1.7s;
}

.halo-arena.is-drag .signal-wave.is-delayed {
  animation-delay: 0.85s;
}

.progress-ring {
  position: absolute;
  inset: 6px;
  width: calc(100% - 12px);
  height: calc(100% - 12px);
  transform: rotate(-90deg);
  pointer-events: none;
  z-index: 2;
}

.ring-track {
  fill: none;
  stroke: var(--stage-track);
  stroke-width: 2.5;
}

.ring-arc {
  fill: none;
  stroke: var(--brand);
  stroke-width: 3.5;
  stroke-linecap: round;
  transition:
    stroke-dashoffset 0.24s cubic-bezier(0.22, 1, 0.36, 1),
    stroke 0.24s ease;
}

.ring-arc.is-indeterminate {
  transform-origin: center;
  animation: ring-spin 1.25s linear infinite;
}

.ring-arc.is-done {
  stroke: var(--success);
}

.ring-arc.is-danger {
  stroke: var(--danger);
  opacity: 0.72;
}

.ring-arc.is-muted {
  stroke: var(--muted);
  opacity: 0.45;
}

.halo-core {
  position: relative;
  z-index: 1;
  width: 72%;
  height: 72%;
  border-radius: 50%;
  background: var(--stage-halo-inner);
  box-shadow: var(--shadow-halo);
  display: grid;
  place-items: center;
  transition: transform 0.26s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.26s ease;
}

.halo-arena.is-drag .silhouette-wrap {
  color: var(--brand-text);
}

.silhouette-wrap {
  position: relative;
  display: grid;
  place-items: center;
  color: var(--stage-outline);
  transition: color 0.24s ease;
}

.silhouette-wrap.is-active {
  color: var(--stage-outline-active);
}

.silhouette-wrap.is-done {
  color: var(--success);
}

.silhouette-wrap.is-danger {
  color: var(--danger);
}

.silhouette-wrap.is-muted {
  color: var(--muted);
}

.silhouette-svg {
  width: 68px;
  height: auto;
}

.silhouette-svg.is-wide {
  width: 88px;
}

.stage-percent {
  position: absolute;
  font-size: 19px;
  font-weight: 650;
  letter-spacing: -0.025em;
  font-variant-numeric: tabular-nums;
  color: var(--brand-text);
  transform: translateY(-4px);
}

.stage-loading-dots {
  position: absolute;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  transform: translateY(-4px);
}

.stage-loading-dots i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--brand);
  animation: dot-bounce 1.2s ease-in-out infinite;
}

.stage-loading-dots i:nth-child(2) {
  animation-delay: 0.18s;
}

.stage-loading-dots i:nth-child(3) {
  animation-delay: 0.36s;
}

.stage-badge-icon {
  position: absolute;
  display: grid;
  place-items: center;
  transform: translateY(-4px);
  animation: badge-pop 0.28s cubic-bezier(0.22, 1, 0.36, 1);
}

.stage-badge-icon.is-done {
  color: var(--success);
}

.stage-badge-icon.is-danger {
  color: var(--danger);
}

.stage-badge-icon.is-muted {
  color: var(--muted);
}

.stage-badge-icon .lucide {
  width: 24px;
  height: 24px;
  stroke-width: 2.3;
}

.stage-pill {
  z-index: 3;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 6px 14px;
  border-radius: 999px;
  background: var(--stage-pill-bg);
  box-shadow: var(--shadow-pill);
  font-size: 12.5px;
  font-weight: 560;
  color: var(--brand-text);
}

.stage-pill-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  flex-shrink: 0;
}

.stage-pill-dot.is-pulsing {
  animation: dot-pulse 1.4s ease-in-out infinite;
}

.stage-pill.is-done {
  color: var(--success);
}

.stage-pill.is-danger {
  color: var(--danger);
}

.stage-pill.is-muted {
  color: var(--ink-secondary);
}

/* Bottom Area */
.stage-bottom {
  width: 100%;
  max-width: 540px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

/* Unified Architectural Drop Zone */
.drop-zone {
  width: 100%;
  min-height: clamp(184px, 32vh, 220px);
  padding: 28px 28px 26px;
  border-radius: 20px;
  background: var(--stage-drop-bg);
  border: 1.5px dashed var(--stage-drop-border);
  box-shadow: var(--shadow-xs);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 20px;
  cursor: pointer;
  transition:
    border-color 0.18s ease,
    box-shadow 0.2s ease,
    background 0.18s ease,
    transform 0.16s cubic-bezier(0.22, 1, 0.36, 1);
}

.drop-zone:hover {
  border-color: var(--stage-drop-hover-border);
  box-shadow: var(--shadow-card-hover);
}

.drop-zone.is-drag {
  border-style: solid;
  border-color: var(--brand);
  box-shadow: 0 0 0 3px var(--brand-ring), var(--shadow-card-hover);
}

.drop-zone-lead {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  gap: 9px;
  font-size: 14.5px;
  font-weight: 540;
  letter-spacing: -0.01em;
  color: var(--ink-secondary);
}

.drop-zone-icon {
  width: 26px;
  height: 26px;
  stroke-width: 1.85;
  color: var(--brand-text);
}

.drop-zone-actions {
  width: 100%;
  max-width: 400px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.drop-zone-actions.is-single {
  max-width: 224px;
  grid-template-columns: 1fr;
}

.drop-action-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  height: 42px;
  padding: 0 18px;
  border-radius: 12px;
  font-size: 13.5px;
  font-weight: 560;
  white-space: nowrap;
  transition:
    background 0.16s ease,
    color 0.16s ease,
    transform 0.12s ease;
}

.drop-action-btn:active {
  transform: scale(0.98);
}

.drop-action-btn .lucide {
  width: 16px;
  height: 16px;
}

.drop-action-btn.is-primary {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.drop-action-btn.is-primary:hover {
  background: var(--brand-soft-hover);
}

.drop-action-btn.is-neutral {
  background: var(--surface-subtle);
  color: var(--ink-secondary);
}

.drop-action-btn.is-neutral:hover {
  background: var(--surface-active);
  color: var(--ink);
}

/* Active Telemetry Card */
.stage-telemetry {
  width: 100%;
  max-width: 440px;
  padding: 12px 13px;
  border-radius: 16px;
  background: var(--stage-strip);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.telemetry-head {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.telemetry-badge {
  width: 32px;
  height: 32px;
  border-radius: 10px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  background: var(--brand-soft);
  color: var(--brand-text);
}

.telemetry-badge .lucide {
  width: 15px;
  height: 15px;
}

.telemetry-title-wrap {
  flex: 1 1 0;
  min-width: 0;
  text-align: left;
}

.telemetry-file {
  display: block;
  width: 100%;
  font-size: 13.5px;
  font-weight: 560;
  letter-spacing: -0.01em;
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.telemetry-count {
  padding: 2px 7px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.4;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.telemetry-stop {
  width: 28px;
  height: 28px;
  background: var(--surface-subtle);
}

.telemetry-stop .lucide {
  width: 14px;
  height: 14px;
}

.telemetry-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 9px;
  border-top: 1px solid var(--line);
  min-width: 0;
}

.telemetry-rate {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  font-size: 12px;
  line-height: 1.3;
  font-variant-numeric: tabular-nums;
}

.telemetry-speed {
  font-weight: 620;
  color: var(--brand-text);
  white-space: nowrap;
  flex-shrink: 0;
}

.telemetry-sep {
  color: var(--muted);
  opacity: 0.6;
  flex-shrink: 0;
}

.telemetry-eta,
.telemetry-phase {
  color: var(--ink-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.telemetry-size {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

/* Outcome Summary & Buttons */
.stage-summary {
  width: 100%;
  max-width: 440px;
  padding: 11px 15px;
  border-radius: 13px;
  background: var(--stage-strip);
  box-shadow: var(--shadow-card);
  text-align: center;
}

.summary-text {
  display: block;
  width: 100%;
  font-size: 13px;
  font-weight: 530;
  color: var(--ink-secondary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stage-outcome-actions {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  max-width: 440px;
}

.stage-outcome-actions > * {
  flex: 1 1 0;
  min-width: 0;
}

/* Bottom Stop Confirmation Drawer */
.drawer-backdrop {
  position: absolute;
  inset: 0;
  z-index: 25;
  background: var(--overlay);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: flex-end;
  justify-content: center;
}

.stop-drawer {
  width: 100%;
  background: var(--surface-elevated);
  border-radius: 20px 20px 0 0;
  padding: 20px 20px calc(20px + env(safe-area-inset-bottom));
  box-shadow: var(--shadow-lg);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
}

.stop-drawer-title {
  margin: 0;
  font-size: 15.5px;
  font-weight: 590;
  color: var(--ink);
}

.stop-drawer-actions {
  width: 100%;
  max-width: 340px;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}

.drawer-enter-active,
.drawer-leave-active {
  transition: opacity 0.2s ease;
}

.drawer-enter-active .stop-drawer,
.drawer-leave-active .stop-drawer {
  transition: transform 0.26s cubic-bezier(0.22, 1, 0.36, 1);
}

.drawer-enter-from,
.drawer-leave-to {
  opacity: 0;
}

.drawer-enter-from .stop-drawer,
.drawer-leave-to .stop-drawer {
  transform: translateY(100%);
}

@keyframes stage-enter {
  from {
    opacity: 0;
    transform: translateY(6px);
  }
}

@keyframes radar-ripple {
  0% {
    transform: scale(0.82);
    opacity: 0;
  }
  16% {
    opacity: 0.95;
  }
  65% {
    opacity: 0.34;
  }
  100% {
    transform: scale(1.24);
    opacity: 0;
  }
}

@keyframes ring-spin {
  to {
    transform: rotate(360deg);
  }
}

@keyframes dot-bounce {
  0%,
  80%,
  100% {
    opacity: 0.28;
    transform: scale(0.85);
  }
  40% {
    opacity: 1;
    transform: scale(1.15);
  }
}

@keyframes badge-pop {
  from {
    opacity: 0;
    transform: translateY(-4px) scale(0.72);
  }
}

@media (max-width: 480px) {
  .drop-zone {
    min-height: 156px;
    padding: 20px 16px;
    border-radius: 18px;
    gap: 16px;
  }
  .drop-zone-lead {
    font-size: 13.5px;
    gap: 7px;
  }
  .drop-zone-icon {
    width: 22px;
    height: 22px;
  }
  .drop-zone-actions {
    max-width: 100%;
    gap: 8px;
  }
  .drop-action-btn {
    height: 40px;
    padding: 0 12px;
  }
}

@media (max-height: 560px) {
  .stage-body {
    padding: 4px var(--pad) 16px;
    gap: 8px;
  }
  .stage-root.is-embedded .stage-body {
    gap: 14px;
  }
  .stage-root.is-embedded .halo-arena {
    width: 148px;
    height: 148px;
  }
  .stage-visual {
    gap: 8px;
  }
  .halo-arena {
    width: 166px;
    height: 166px;
  }
  .stage-telemetry {
    padding: 10px 12px;
    gap: 8px;
  }
  .telemetry-footer {
    padding-top: 7px;
  }
  .silhouette-svg {
    width: 56px;
  }
  .silhouette-svg.is-wide {
    width: 72px;
  }
  .drop-zone {
    min-height: 152px;
    padding: 18px 20px;
    gap: 14px;
  }
  .drop-zone-lead {
    gap: 6px;
    font-size: 13.5px;
  }
  .drop-zone-icon {
    width: 22px;
    height: 22px;
  }
  .drop-action-btn {
    height: 38px;
  }
}
</style>
