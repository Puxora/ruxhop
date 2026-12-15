<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ChevronLeft, Download, FolderArchive, FolderOpen, RefreshCw, X } from 'lucide-vue-next'
import { size as formatSize } from '../i18n'
import { createSpeedTracker } from '../speed'

export type StageMode = 'idle' | 'active' | 'done' | 'failed' | 'cancelled'

const props = defineProps<{
  peerName: string
  peerKind?: string
  mode: StageMode
  incoming?: boolean
  phase?: string
  fileName?: string
  doneBytes?: number
  totalBytes?: number
  itemIndex?: number
  itemCount?: number
  errorCode?: string
  allowFolder?: boolean
  canReveal?: boolean
  canRetry?: boolean
  downloadUrl?: string
  dragActive?: boolean
}>()

const emit = defineEmits<{
  back: []
  pickFiles: []
  pickFolder: []
  cancel: []
  retry: []
  reveal: []
  reset: []
}>()

const { t, te } = useI18n()
const confirmStop = ref(false)
const tracker = createSpeedTracker()
const speedText = ref('')
const etaSeconds = ref<number | null>(null)

const isActive = computed(() => props.mode === 'active')
const isDataTransferring = computed(
  () => isActive.value && (props.phase === 'sending' || props.phase === 'receiving'),
)

const percent = computed(() => {
  if (!isActive.value) return 0
  const total = props.totalBytes || 1
  return Math.min(100, Math.max(0, Math.round(((props.doneBytes || 0) / total) * 100)))
})

watch(
  () => [props.mode, props.fileName, props.phase, props.doneBytes, props.totalBytes] as const,
  ([mode, fileName, phase, done, total]) => {
    if (mode !== 'active') {
      confirmStop.value = false
      tracker.reset()
      speedText.value = ''
      etaSeconds.value = null
      return
    }
    if (phase === 'sending' || phase === 'receiving') {
      const stats = tracker.update(`${fileName || ''}:${total || 0}`, done || 0, total || 0)
      speedText.value = stats.speedText
      etaSeconds.value = stats.etaSeconds
    } else {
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
  if (props.mode === 'failed' || props.mode === 'cancelled') return 'is-danger'
  return 'is-active'
})

const pillLabel = computed(() => {
  if (props.mode === 'active') {
    if (props.phase === 'hashing' || props.phase === 'connecting' || props.phase === 'waiting' || props.phase === 'verifying' || props.phase === 'packing') {
      return t('status.' + props.phase)
    }
    if (props.incoming) return t('stageReceivingCount')
    const count = props.itemCount || 1
    if (count > 1) {
      return t('stageSendingIndex', { i: props.itemIndex || 1, n: count })
    }
    return t('stageSendingCount', { n: count })
  }
  if (props.mode === 'done') return t(props.incoming ? 'stageReceiveDone' : 'stageSendDone')
  if (props.mode === 'cancelled') return t('stageCancelled')
  return t(props.incoming ? 'stageReceiveFailed' : 'stageSendFailed')
})

const etaText = computed(() => {
  if (etaSeconds.value === null) return ''
  if (etaSeconds.value <= 1) return t('etaAlmost')
  if (etaSeconds.value < 60) return t('etaSeconds', { n: etaSeconds.value })
  return t('etaMinutes', { n: Math.ceil(etaSeconds.value / 60) })
})

const activeStripText = computed(() => {
  if (isDataTransferring.value && speedText.value) {
    return etaText.value ? `${speedText.value}  |  ${etaText.value}` : speedText.value
  }
  if (props.totalBytes && props.totalBytes > 0) {
    return `${formatSize(props.doneBytes || 0)} / ${formatSize(props.totalBytes)}`
  }
  return props.fileName || t('status.' + (props.phase || 'connecting'))
})

const outcomeMessage = computed(() => {
  if (props.mode === 'done') {
    if (props.fileName) {
      return props.totalBytes
        ? `${props.fileName} · ${formatSize(props.totalBytes)}`
        : props.fileName
    }
    return t('savedToInbox')
  }
  if (props.mode === 'cancelled' || props.errorCode === 'denied' || props.errorCode === 'cancelled') {
    return t('peerCancelled')
  }
  if (props.errorCode && te('error.' + props.errorCode)) {
    return t('error.' + props.errorCode)
  }
  return t('error.failed')
})

function handleClose() {
  if (isActive.value) {
    confirmStop.value = true
  } else {
    emit('back')
  }
}

function handleConfirmStop() {
  confirmStop.value = false
  emit('cancel')
}
</script>

<template>
  <section class="stage-root">
    <div class="stage-nav">
      <button type="button" class="stage-nav-btn" :title="t('back')" @click="emit('back')">
        <ChevronLeft />
      </button>
      <button type="button" class="stage-nav-btn" :title="t('close')" @click="handleClose">
        <X />
      </button>
    </div>

    <div class="stage-body">
      <h1 class="stage-peer" :title="peerName">{{ peerName }}</h1>

      <div class="stage-visual">
        <div
          class="halo-outer"
          :class="{ 'is-pulsing': isActive, 'is-drag': dragActive && mode === 'idle' }"
        >
          <div class="halo-inner">
            <div class="silhouette-wrap" :class="{ 'is-active': isActive, 'is-done': mode === 'done' }">
              <!-- Phone silhouette -->
              <svg
                v-if="deviceType === 'phone'"
                class="silhouette-svg"
                viewBox="0 0 88 124"
                fill="none"
                aria-hidden="true"
              >
                <rect x="14" y="6" width="60" height="112" rx="14" stroke="currentColor" stroke-width="2.6" />
                <line x1="36" y1="15" x2="52" y2="15" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
              </svg>

              <!-- Web browser silhouette -->
              <svg
                v-else-if="deviceType === 'web'"
                class="silhouette-svg is-wide"
                viewBox="0 0 124 96"
                fill="none"
                aria-hidden="true"
              >
                <rect x="10" y="12" width="104" height="72" rx="12" stroke="currentColor" stroke-width="2.6" />
                <line x1="11" y1="28" x2="113" y2="28" stroke="currentColor" stroke-width="2.2" />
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
                <rect x="10" y="10" width="108" height="72" rx="12" stroke="currentColor" stroke-width="2.6" />
                <line x1="50" y1="82" x2="46" y2="94" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
                <line x1="78" y1="82" x2="82" y2="94" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
                <line x1="38" y1="94" x2="90" y2="94" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
              </svg>

              <span v-if="isActive" class="stage-percent">{{ percent }}%</span>
              <span v-else-if="mode === 'done'" class="stage-check"><Check /></span>
            </div>
          </div>
        </div>

        <div v-if="mode !== 'idle'" class="stage-pill" :class="pillState">
          <span class="stage-pill-dot" />
          <span>{{ pillLabel }}</span>
        </div>
      </div>

      <div class="stage-bottom">
        <template v-if="mode === 'idle'">
          <button
            type="button"
            class="stage-drop-card"
            :class="{ 'is-drag': dragActive }"
            @click="emit('pickFiles')"
          >
            <span>{{ t('stageDropLead') }}</span>
            <span class="stage-choose-link">{{ t('stageChooseLink') }}</span>
          </button>

          <button
            v-if="allowFolder"
            type="button"
            class="stage-subtle-link"
            @click="emit('pickFolder')"
          >
            <FolderArchive />
            <span>{{ t('folder') }}</span>
          </button>
        </template>

        <template v-else-if="mode === 'active'">
          <div class="stage-info-strip">
            <span class="stage-strip-main">{{ activeStripText }}</span>
            <span v-if="fileName" class="stage-strip-file" :title="fileName">{{ fileName }}</span>
          </div>
        </template>

        <template v-else>
          <div class="stage-info-strip">
            <span class="stage-strip-main" :title="outcomeMessage">{{ outcomeMessage }}</span>
          </div>

          <div class="stage-outcome-actions">
            <button
              v-if="mode === 'done' && canReveal"
              type="button"
              class="btn btn-soft"
              @click="emit('reveal')"
            >
              <FolderOpen />{{ t('reveal') }}
            </button>

            <a
              v-else-if="mode === 'done' && downloadUrl"
              class="btn btn-primary"
              :download="fileName"
              :href="downloadUrl"
            >
              <Download />{{ t('download') }}
            </a>

            <button
              v-if="(mode === 'failed' || mode === 'cancelled') && canRetry"
              type="button"
              class="btn btn-primary"
              @click="emit('retry')"
            >
              <RefreshCw />{{ t('retry') }}
            </button>

            <button type="button" class="btn btn-secondary" @click="emit('reset')">
              {{ t('sendMore') }}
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

.stage-nav {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 14px 4px;
}

.stage-nav-btn {
  width: 34px;
  height: 34px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: var(--ink-secondary);
  transition: background 0.16s ease, color 0.16s ease, transform 0.14s ease;
}

.stage-nav-btn:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.stage-nav-btn:active {
  transform: scale(0.92);
}

.stage-nav-btn .lucide {
  width: 19px;
  height: 19px;
}

.stage-body {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  padding: 4px var(--pad) 22px;
  gap: 12px;
  overflow-y: auto;
}

.stage-peer {
  margin: 0;
  max-width: 100%;
  padding: 0 12px;
  font-size: clamp(20px, 5vw, 24px);
  font-weight: 530;
  letter-spacing: -0.02em;
  color: var(--ink);
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stage-visual {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  margin: auto 0;
  padding-bottom: 14px;
}

.halo-outer {
  width: clamp(192px, 44vmin, 248px);
  height: clamp(192px, 44vmin, 248px);
  border-radius: 50%;
  background: var(--stage-halo-outer);
  display: grid;
  place-items: center;
  transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.28s ease;
}

.halo-outer.is-drag {
  transform: scale(1.04);
  box-shadow: 0 0 0 2px var(--brand);
}

.halo-outer.is-pulsing {
  animation: halo-breathe 2.6s ease-in-out infinite;
}

.halo-inner {
  width: 72%;
  height: 72%;
  border-radius: 50%;
  background: var(--stage-halo-inner);
  box-shadow: var(--shadow-halo);
  display: grid;
  place-items: center;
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

.silhouette-svg {
  width: 76px;
  height: auto;
}

.silhouette-svg.is-wide {
  width: 96px;
}

.stage-percent {
  position: absolute;
  font-size: 21px;
  font-weight: 640;
  letter-spacing: -0.02em;
  font-variant-numeric: tabular-nums;
  color: var(--brand-text);
  transform: translateY(-2px);
}

.stage-check {
  position: absolute;
  display: grid;
  place-items: center;
  color: var(--success);
  transform: translateY(-2px);
}

.stage-check .lucide {
  width: 28px;
  height: 28px;
  stroke-width: 2.4;
}

.stage-pill {
  margin-top: -22px;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 6px 15px;
  border-radius: 999px;
  background: var(--stage-pill-bg);
  box-shadow: var(--shadow-pill);
  font-size: 13px;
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

.stage-pill.is-done {
  color: var(--success);
}

.stage-pill.is-danger {
  color: var(--danger);
}

.stage-bottom {
  width: 100%;
  max-width: 348px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

.stage-drop-card {
  width: 100%;
  min-height: 76px;
  padding: 18px 20px;
  border-radius: 18px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 2px;
  font-size: 14px;
  color: var(--ink-secondary);
  transition: transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.2s ease, background 0.18s ease;
}

.stage-drop-card:hover {
  transform: translateY(-1px);
  box-shadow: var(--shadow-card-hover);
}

.stage-drop-card:active {
  transform: scale(0.988);
}

.stage-drop-card.is-drag {
  box-shadow: 0 0 0 2px var(--brand), var(--shadow-card-hover);
}

.stage-choose-link {
  color: var(--brand-text);
  font-weight: 560;
}

.stage-subtle-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 12px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 520;
  color: var(--muted);
}

.stage-subtle-link:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.stage-subtle-link .lucide {
  width: 14px;
  height: 14px;
}

.stage-info-strip {
  width: 100%;
  padding: 13px 16px;
  border-radius: 14px;
  background: var(--stage-strip);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  text-align: center;
}

.stage-strip-main {
  max-width: 100%;
  font-size: 13.5px;
  font-weight: 520;
  color: var(--ink-secondary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stage-strip-file {
  max-width: 100%;
  font-size: 12px;
  color: var(--muted);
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
  display: flex;
  align-items: flex-end;
  justify-content: center;
}

.stop-drawer {
  width: 100%;
  background: var(--surface-elevated);
  border-radius: 22px 22px 0 0;
  padding: 22px 20px calc(20px + env(safe-area-inset-bottom));
  box-shadow: var(--shadow-lg);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 18px;
}

.stop-drawer-title {
  margin: 0;
  font-size: 16px;
  font-weight: 580;
  color: var(--ink);
}

.stop-drawer-actions {
  width: 100%;
  max-width: 340px;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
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
    transform: translateY(8px);
  }
}

@keyframes halo-breathe {
  0%,
  100% {
    transform: scale(1);
  }
  50% {
    transform: scale(1.035);
  }
}

@media (max-height: 560px) {
  .halo-outer {
    width: 168px;
    height: 168px;
  }
  .silhouette-svg {
    width: 64px;
  }
  .silhouette-svg.is-wide {
    width: 82px;
  }
  .stage-drop-card {
    min-height: 60px;
    padding: 14px 16px;
  }
}
</style>
