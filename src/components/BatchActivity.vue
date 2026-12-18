<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight } from 'lucide-vue-next'
import type { Batch } from '../account'
import type { Job } from '../desktop'
import { size } from '../i18n'
import { createSpeedTracker } from '../speed'
import { batchJobs, summarizeBatch } from '../utils/transfers'
import TransferCard from './TransferCard.vue'

const props = defineProps<{
  batch: Batch
  jobs?: Job[]
  peerName?: string
  compact?: boolean
  collapsible?: boolean
}>()

defineEmits<{
  stop: [id: string]
  cancelItem: [id: string, index: number]
  retry: [peer: string]
}>()

const { t } = useI18n()
const expanded = ref(false)
const collapsed = computed(() => props.collapsible && !expanded.value)
const summary = computed(() => summarizeBatch(props.batch, props.jobs ?? []))
const tracker = createSpeedTracker()
const telemetry = ref('')

watch(
  summary,
  ({ id, doneBytes, totalBytes }) => {
    const { speedText, etaSeconds } = tracker.update(id || '', doneBytes, totalBytes)
    const eta =
      etaSeconds == null
        ? ''
        : etaSeconds < 60
          ? t('etaSeconds', { n: etaSeconds })
          : t('etaMinutes', { n: Math.ceil(etaSeconds / 60) })
    telemetry.value = [speedText, eta].filter(Boolean).join(' · ')
  },
  { immediate: true },
)

function rowPriority(status: string, running: boolean): number {
  if (running && status !== 'queued') return 0
  if (status === 'queued') return 1
  if (status === 'failed' || status === 'denied' || status === 'cancelled') return 2
  return 3
}

const rows = computed(() => {
  const active = new Map(batchJobs(props.batch, props.jobs ?? []).map((job) => [job.batch!.index, job]))
  const mapped = props.batch.items
    .map((item, index) => {
      const job = active.get(index + 1)
      const running = item.status === 'sending' || item.status === 'queued'
      const status = item.status === 'sending' ? job?.status || item.phase || 'packing' : item.status
      const done = job ? (job.status === 'hashing' ? job.prepared : job.done) : item.progress
      return {
        index,
        name: item.name,
        bytes: job?.size || item.size || 0,
        running,
        status,
        done,
      }
    })
    .filter((row) => !props.compact || row.running)

  return mapped.sort((a, b) => {
    const diff = rowPriority(a.status, a.running) - rowPriority(b.status, b.running)
    return diff !== 0 ? diff : a.index - b.index
  })
})
</script>

<template>
  <section class="batch" :class="{ compact, 'is-failed': !batch.running }">
    <div class="batch-summary-card">
      <div class="batch-heading">
        <div class="batch-title-group">
          <button
            v-if="collapsible && batch.running"
            type="button"
            class="batch-expand"
            :aria-expanded="expanded"
            @click="expanded = !expanded"
          >
            <component :is="expanded ? ChevronDown : ChevronRight" :size="16" />
            <strong>{{ peerName }}</strong>
          </button>
          <strong v-else-if="peerName" class="batch-peer">{{ peerName }}</strong>

          <span v-if="batch.running" class="batch-percent">{{ summary.percent }}%</span>
          <span class="batch-sub">
            {{
              batch.running
                ? t('batchActivity', { active: summary.active, saved: summary.saved, count: summary.count })
                : t('batchFailed', { n: summary.count - summary.saved })
            }}
          </span>
        </div>

        <button
          v-if="!batch.running || collapsed || summary.count > 1"
          type="button"
          class="batch-action-btn"
          :class="{ 'is-primary': !batch.running }"
          @click="batch.running ? $emit('stop', batch.id!) : $emit('retry', batch.peer)"
        >
          {{ t(batch.running ? 'stopAll' : 'retryFailed') }}
        </button>
      </div>

      <template v-if="batch.running">
        <div class="batch-meter">
          <div class="batch-meter-fill" :style="{ width: summary.percent + '%' }" />
        </div>
        <div class="batch-stats">
          <span class="batch-bytes">{{ size(summary.doneBytes) }} / {{ size(summary.totalBytes) }}</span>
          <span v-if="telemetry" class="batch-telemetry">{{ telemetry }}</span>
        </div>
      </template>
    </div>

    <div v-if="batch.running && !collapsed && rows.length" class="batch-queue-card">
      <div class="batch-items">
        <TransferCard
          v-for="row in rows"
          :key="row.index"
          :name="row.name"
          :bytes="row.bytes"
          :status="row.status"
          :incoming="false"
          :active="row.running"
          :done-bytes="row.done"
          batch-item
          @cancel="$emit('cancelItem', batch.id!, row.index)"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.batch {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 12px 0 0;
  gap: 12px;
}

.batch.compact {
  flex: none;
  margin-bottom: 18px;
  padding: 0;
  gap: 10px;
}

.batch-summary-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 15px 16px;
  border-radius: 16px;
  background: var(--win-card, var(--surface-subtle));
  border: 1px solid var(--win-line, var(--line));
}

.batch-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.batch-title-group {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}

.batch-expand {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0;
  color: var(--win-ink, var(--ink));
  font-size: 13.5px;
  font-weight: 600;
  background: none;
  border: 0;
  cursor: pointer;
  max-width: 180px;
}

.batch-expand svg {
  flex: none;
  color: var(--win-ink-2, var(--ink-secondary));
}

.batch-peer {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--win-ink, var(--ink));
  max-width: 180px;
}

.batch-expand strong,
.batch-peer {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.batch-percent {
  font-size: 17px;
  font-weight: 650;
  letter-spacing: -0.02em;
  color: var(--win-ink, var(--ink));
  font-variant-numeric: tabular-nums;
}

.batch-sub {
  font-size: 12.5px;
  color: var(--win-ink-2, var(--ink-secondary));
  font-variant-numeric: tabular-nums;
}

.batch-action-btn {
  flex-shrink: 0;
  height: 30px;
  padding: 0 12px;
  border-radius: 999px;
  border: 1px solid var(--win-line-strong, var(--line));
  background: var(--win-canvas-bg, var(--surface-elevated));
  color: var(--win-ink-2, var(--ink-secondary));
  font-size: 12px;
  font-weight: 560;
  cursor: pointer;
  white-space: nowrap;
  transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
}

.batch-action-btn:hover {
  background: var(--win-card-hover, var(--surface-hover));
  color: var(--win-ink, var(--ink));
}

.batch-action-btn.is-primary {
  background: var(--win-accent, var(--brand));
  border-color: transparent;
  color: var(--win-on-accent, var(--on-brand));
}

.batch-action-btn.is-primary:hover {
  opacity: 0.92;
}

.batch-meter {
  height: 5px;
  border-radius: 999px;
  background: var(--win-line-strong, var(--line));
  overflow: hidden;
  flex-shrink: 0;
}

.batch-meter-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--win-accent, var(--brand));
  transition: width 160ms ease;
}

.batch-stats {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 12px;
  color: var(--win-ink-2, var(--ink-secondary));
  font-variant-numeric: tabular-nums;
}

.batch-telemetry {
  color: var(--win-ink-3, var(--muted));
  white-space: nowrap;
}

.batch-queue-card {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-radius: 16px;
  background: var(--win-canvas-bg, var(--surface-elevated));
  border: 1px solid var(--win-line, var(--line));
  overflow: hidden;
}

[data-theme="dark"] .batch-queue-card {
  background: var(--win-card, var(--surface-elevated));
}

.batch-items {
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
  scrollbar-color: var(--win-line-strong, rgba(128, 128, 128, 0.28)) transparent;
}

.batch-items::-webkit-scrollbar {
  width: 5px;
}

.batch-items::-webkit-scrollbar-track {
  background: transparent;
}

.batch-items::-webkit-scrollbar-thumb {
  background: var(--win-line-strong, rgba(128, 128, 128, 0.28));
  border-radius: 999px;
}

.batch-items::-webkit-scrollbar-thumb:hover {
  background: var(--win-ink-3, rgba(128, 128, 128, 0.45));
}

.batch-items::-webkit-scrollbar-button {
  display: none;
  width: 0;
  height: 0;
}

.compact .batch-items {
  max-height: 300px;
}
</style>
