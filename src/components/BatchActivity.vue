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
const collapsed = computed(() => Boolean(props.collapsible) && !expanded.value)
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

const statusLine = computed(() => {
  if (!props.batch.running) {
    return t('batchFailed', { n: summary.value.count - summary.value.saved })
  }
  const countPart = t('batchResult', { ok: summary.value.saved, n: summary.value.count })
  const progressPart =
    telemetry.value
    || (summary.value.totalBytes > 0
      ? `${size(summary.value.doneBytes)} / ${size(summary.value.totalBytes)}`
      : '')
  return [countPart, progressPart].filter(Boolean).join(' · ')
})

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
  <section class="batch" :class="{ compact, 'is-collapsed': collapsed, 'is-failed': !batch.running }">
    <!-- Failed batch summary card (compact single row with retry action) -->
    <div v-if="!batch.running" class="batch-notice-card">
      <div class="batch-title-group">
        <strong v-if="peerName" class="batch-peer">{{ peerName }}</strong>
        <span class="batch-sub">{{ statusLine }}</span>
      </div>
      <button type="button" class="batch-retry-btn" @click="$emit('retry', batch.peer)">
        {{ t('retryFailed') }}
      </button>
    </div>

    <!-- Collapsed multi-peer summary card (only in History when multiple peers are active) -->
    <div v-else-if="collapsed" class="batch-collapsed-card">
      <div class="batch-toolbar-row">
        <button
          type="button"
          class="batch-expand"
          :aria-expanded="expanded"
          @click="expanded = !expanded"
        >
          <ChevronRight :size="15" />
          <strong v-if="peerName">{{ peerName }}</strong>
          <span class="batch-pct">{{ summary.percent }}%</span>
          <span class="batch-sub">{{ statusLine }}</span>
        </button>

        <button type="button" class="batch-cancel-link" @click="$emit('stop', batch.id!)">
          {{ t('stopAll') }}
        </button>
      </div>
      <div class="batch-collapsed-meter">
        <div class="batch-collapsed-fill" :style="{ width: summary.percent + '%' }" />
      </div>
    </div>

    <!-- Expanded active view: quiet borderless header strip + single primary file list card -->
    <template v-else>
      <div class="batch-header-strip">
        <div class="batch-title-group">
          <button
            v-if="collapsible"
            type="button"
            class="batch-expand"
            :aria-expanded="expanded"
            @click="expanded = !expanded"
          >
            <ChevronDown :size="15" />
            <strong v-if="peerName">{{ peerName }}</strong>
          </button>
          <strong v-else-if="peerName" class="batch-peer">{{ peerName }}</strong>
          <span class="batch-sub">{{ statusLine }}</span>
        </div>

        <button
          v-if="summary.count > 1"
          type="button"
          class="batch-cancel-link"
          @click="$emit('stop', batch.id!)"
        >
          {{ t('stopAll') }}
        </button>
      </div>

      <div v-if="rows.length" class="batch-queue-card">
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
    </template>
  </section>
</template>

<style scoped>
.batch {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 10px 0 0;
  gap: 8px;
}

.batch.compact {
  flex: none;
  margin-bottom: 18px;
  padding: 0;
}

.batch-header-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 4px;
  min-height: 26px;
}

.batch-notice-card,
.batch-collapsed-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 13px 15px;
  border-radius: 16px;
  background: var(--win-card, var(--surface-subtle));
  border: 1px solid var(--win-line, var(--line));
}

.batch-notice-card {
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
}

.batch-toolbar-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.batch-title-group {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.batch-expand {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0;
  color: var(--win-ink, var(--ink));
  font-size: 13px;
  background: none;
  border: 0;
  cursor: pointer;
  min-width: 0;
}

.batch-expand svg {
  flex: none;
  color: var(--win-ink-2, var(--ink-secondary));
}

.batch-peer,
.batch-expand strong {
  font-size: 13px;
  font-weight: 600;
  color: var(--win-ink, var(--ink));
  max-width: 160px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.batch-pct {
  font-size: 13px;
  font-weight: 640;
  color: var(--win-ink, var(--ink));
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}

.batch-sub {
  font-size: 12.5px;
  color: var(--win-ink-2, var(--ink-secondary));
  font-variant-numeric: tabular-nums;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.batch-cancel-link {
  flex-shrink: 0;
  padding: 4px 8px;
  border-radius: 8px;
  border: 0;
  background: transparent;
  color: var(--win-ink-2, var(--ink-secondary));
  font-size: 12.5px;
  font-weight: 540;
  cursor: pointer;
  white-space: nowrap;
  transition: background 140ms ease, color 140ms ease;
}

.batch-cancel-link:hover {
  background: var(--win-danger-soft, var(--danger-soft));
  color: var(--win-danger, var(--danger));
}

.batch-retry-btn {
  flex-shrink: 0;
  height: 30px;
  padding: 0 13px;
  border-radius: 999px;
  border: 0;
  background: var(--win-accent, var(--brand));
  color: var(--win-on-accent, var(--on-brand));
  font-size: 12px;
  font-weight: 580;
  cursor: pointer;
  white-space: nowrap;
  transition: opacity 140ms ease;
}

.batch-retry-btn:hover {
  opacity: 0.92;
}

.batch-collapsed-meter {
  height: 4px;
  border-radius: 999px;
  background: var(--win-line-strong, var(--line));
  overflow: hidden;
}

.batch-collapsed-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--win-accent, var(--brand));
  transition: width 160ms ease;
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
