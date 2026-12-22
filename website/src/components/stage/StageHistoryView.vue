<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowDownLeft, ArrowUpRight, Check, MoreHorizontal, Trash2, X } from 'lucide-vue-next'

type PeerKey = 'server' | 'macbook' | 'phone'

interface DemoJob {
  file: string
  sizeMb: number
  sizeLabel: string
  peerKey: PeerKey
  baseSpeed: number
}

interface TransferItem {
  id: string
  file: string
  size: string
  peerKey: PeerKey
  time: string
  incoming: boolean
}

const { t } = useI18n()

const demoJobs: DemoJob[] = [
  { file: 'release-0.5.5.zip', sizeMb: 482, sizeLabel: '482 MB', peerKey: 'server', baseSpeed: 318 },
  { file: 'design-assets.tar', sizeMb: 186, sizeLabel: '186 MB', peerKey: 'macbook', baseSpeed: 284 },
  { file: 'IMG_4821.HEIC', sizeMb: 28.4, sizeLabel: '28.4 MB', peerKey: 'phone', baseSpeed: 142 },
]

const jobIndex = ref(0)
const progress = ref(24)
const phase = ref<'sending' | 'done'>('sending')
const speed = ref(demoJobs[0].baseSpeed)
const paused = ref(false)
let seq = 10

const historyRecords = ref<TransferItem[]>([
  { id: 'r1', file: 'index.html', size: '25.0 KB', peerKey: 'macbook', time: '22:07', incoming: false },
  { id: 'r2', file: 'serve.mjs', size: '6.0 KB', peerKey: 'server', time: '22:07', incoming: false },
])

const activeJob = computed(() => demoJobs[jobIndex.value])

const transferredLabel = computed(() => {
  const mb = (activeJob.value.sizeMb * progress.value) / 100
  return `${mb.toFixed(1)} MB`
})

const etaSeconds = computed(() => {
  const remainMb = Math.max(0, activeJob.value.sizeMb * (1 - progress.value / 100))
  return Math.max(1, Math.ceil((remainMb / Math.max(1, speed.value)) * 2.5))
})

let tickTimer: ReturnType<typeof setInterval> | undefined
let nextJobTimer: ReturnType<typeof setTimeout> | undefined

function advanceTick() {
  if (paused.value || phase.value !== 'sending' || (typeof document !== 'undefined' && document.hidden)) {
    return
  }

  const step = 2.6 + (progress.value % 3) * 0.6
  progress.value = Math.min(100, Number((progress.value + step).toFixed(1)))

  const jitter = Math.round(Math.sin(progress.value * 0.35) * 14)
  speed.value = Math.max(48, activeJob.value.baseSpeed + jitter)

  if (progress.value >= 100) {
    phase.value = 'done'
    const finished = activeJob.value
    nextJobTimer = setTimeout(() => {
      historyRecords.value = [
        {
          id: `r-${++seq}`,
          file: finished.file,
          size: finished.sizeLabel,
          peerKey: finished.peerKey,
          time: t('stage.justNow'),
          incoming: false,
        },
        ...historyRecords.value.slice(0, 1),
      ]
      jobIndex.value = (jobIndex.value + 1) % demoJobs.length
      progress.value = 6
      speed.value = demoJobs[jobIndex.value].baseSpeed
      phase.value = 'sending'
    }, 1500)
  }
}

onMounted(() => {
  const reduced =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  if (reduced) {
    progress.value = 68
    return
  }
  tickTimer = setInterval(advanceTick, 130)
})

onBeforeUnmount(() => {
  if (tickTimer) clearInterval(tickTimer)
  if (nextJobTimer) clearTimeout(nextJobTimer)
})
</script>

<template>
  <div class="canvas-pane" @mouseenter="paused = true" @mouseleave="paused = false">
    <div class="pane-head">
      <h2 class="pane-title">{{ t('stage.historyHeading') }}</h2>
      <span class="clear-pill" aria-hidden="true">
        <Trash2 class="h-3.5 w-3.5" />
        <span>{{ t('stage.clearRecords') }}</span>
      </span>
    </div>

    <div class="active-batch-summary">
      <strong>{{ t(`stage.devices.${activeJob.peerKey}.name`) }}</strong>
      <span v-if="phase === 'done'" class="batch-done-text">{{ t('stage.batchDoneSummary') }}</span>
      <span v-else>{{ t('stage.batchSummaryLive', { speed, seconds: etaSeconds }) }}</span>
    </div>

    <div class="active-tx-card" :class="{ 'is-done': phase === 'done' }">
      <div class="active-tx-top">
        <span class="tx-tile" :class="{ 'is-done': phase === 'done' }">
          <Check v-if="phase === 'done'" class="h-3.5 w-3.5" />
          <ArrowUpRight v-else class="h-3.5 w-3.5" />
        </span>
        <div class="tx-info">
          <div class="tx-name">{{ activeJob.file }}</div>
          <div class="tx-sub">{{ transferredLabel }} / {{ activeJob.sizeLabel }}</div>
        </div>
        <span class="active-tx-pct" :class="{ 'is-done': phase === 'done' }">
          {{ Math.round(progress) }}%
        </span>
        <span class="mini-ico-btn" aria-hidden="true">
          <Check v-if="phase === 'done'" class="h-3.5 w-3.5 is-done-ico" />
          <X v-else class="h-3.5 w-3.5" />
        </span>
      </div>
      <div class="active-tx-track">
        <div
          class="active-tx-fill"
          :class="{ 'is-done': phase === 'done' }"
          :style="{ width: `${progress}%` }"
        />
      </div>
    </div>

    <div class="history-day-label">{{ t('stage.today') }}</div>

    <TransitionGroup name="tx-list" tag="div" class="history-group-card">
      <article v-for="rec in historyRecords" :key="rec.id" class="tx-group-row">
        <span class="tx-tile">
          <ArrowDownLeft v-if="rec.incoming" class="h-3.5 w-3.5" />
          <ArrowUpRight v-else class="h-3.5 w-3.5" />
        </span>

        <div class="tx-info">
          <div class="tx-name">{{ rec.file }}</div>
          <div class="tx-meta">
            <span>{{ t(rec.incoming ? 'stage.receivedFrom' : 'stage.sentTo', { name: t(`stage.devices.${rec.peerKey}.name`) }) }}</span>
            <span>·</span>
            <span>{{ rec.size }}</span>
            <span>·</span>
            <span>{{ rec.time }}</span>
          </div>
        </div>

        <span class="mini-ico-btn" aria-hidden="true">
          <MoreHorizontal class="h-4 w-4" />
        </span>
      </article>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.canvas-pane {
  flex: 1;
  display: flex;
  flex-direction: column;
}

.pane-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}

.pane-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  color: var(--ink);
}

.clear-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 12px;
  border-radius: 999px;
  background: var(--stage-card);
  border: 1px solid var(--line);
  color: var(--brand-text);
  font-size: 12px;
  font-weight: 600;
}

.active-batch-summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  color: var(--ink-secondary);
  margin-bottom: 10px;
  font-variant-numeric: tabular-nums;
}

.active-batch-summary strong {
  color: var(--ink);
  font-weight: 700;
}

.batch-done-text {
  color: var(--success);
  font-weight: 600;
}

.active-tx-card {
  padding: 13px 15px;
  border-radius: 14px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  transition: border-color 220ms ease;
}

.active-tx-card.is-done {
  border-color: var(--success-soft);
}

.active-tx-top {
  display: flex;
  align-items: center;
  gap: 11px;
}

.tx-tile {
  width: 32px;
  height: 32px;
  border-radius: 9px;
  background: var(--stage-card);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  transition: background-color 200ms ease, color 200ms ease;
}

.tx-tile.is-done {
  background: var(--success-soft);
  color: var(--success);
}

.tx-info {
  flex: 1;
  min-width: 0;
}

.tx-name {
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 650;
  color: var(--ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tx-sub {
  margin-top: 2px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--ink-muted);
  font-variant-numeric: tabular-nums;
}

.active-tx-pct {
  font-family: var(--font-mono);
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
  min-width: 34px;
  text-align: right;
}

.active-tx-pct.is-done {
  color: var(--success);
}

.mini-ico-btn {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  color: var(--ink-muted);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.is-done-ico {
  color: var(--success);
}

.active-tx-track {
  margin-top: 10px;
  height: 3px;
  border-radius: 999px;
  background: var(--line);
  overflow: hidden;
}

.active-tx-fill {
  position: relative;
  height: 100%;
  border-radius: 999px;
  background: var(--brand);
  transition: width 140ms linear, background-color 220ms ease;
  overflow: hidden;
}

.active-tx-fill::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(90deg, transparent 0%, rgba(255, 255, 255, 0.45) 50%, transparent 100%);
  transform: translateX(-100%);
  animation: bar-sheen 1.4s ease-in-out infinite;
}

.active-tx-fill.is-done {
  background: var(--success);
}

.active-tx-fill.is-done::after {
  animation: none;
  opacity: 0;
}

@keyframes bar-sheen {
  to {
    transform: translateX(100%);
  }
}

.history-day-label {
  margin: 18px 0 8px;
  font-size: 12px;
  font-weight: 500;
  color: var(--ink-muted);
}

.history-group-card {
  position: relative;
  border-radius: 14px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  overflow: hidden;
}

.tx-group-row {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 12px 15px;
  border-bottom: 1px solid var(--line);
  background: var(--stage-canvas);
  transition: background-color 140ms ease;
}

.tx-group-row:last-child {
  border-bottom: none;
}

.tx-group-row:hover {
  background: var(--stage-card);
}

.tx-meta {
  margin-top: 2px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--ink-muted);
}

.tx-list-enter-active,
.tx-list-leave-active,
.tx-list-move {
  transition: transform 340ms var(--ease-out-expo), opacity 280ms ease;
}

.tx-list-enter-from {
  opacity: 0;
  transform: translateY(-10px);
}

.tx-list-leave-active {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
}

.tx-list-leave-to {
  opacity: 0;
  transform: translateY(10px);
}

@media (prefers-reduced-motion: reduce) {
  .active-tx-fill::after {
    animation: none;
  }
}
</style>
