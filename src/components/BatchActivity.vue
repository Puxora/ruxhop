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
watch(summary, ({ id, doneBytes, totalBytes }) => {
  const { speedText, etaSeconds } = tracker.update(id || '', doneBytes, totalBytes)
  const eta = etaSeconds == null ? '' : etaSeconds < 60
    ? t('etaSeconds', { n: etaSeconds })
    : t('etaMinutes', { n: Math.ceil(etaSeconds / 60) })
  telemetry.value = [speedText, eta].filter(Boolean).join(' · ')
}, { immediate: true })

const rows = computed(() => {
  const active = new Map(batchJobs(props.batch, props.jobs ?? []).map(job => [job.batch!.index, job]))
  return props.batch.items.map((item, index) => {
    const job = active.get(index + 1)
    const running = item.status === 'sending' || item.status === 'queued'
    const status = item.status === 'sending' ? job?.status || item.phase || 'packing' : item.status
    const done = job ? (job.status === 'hashing' ? job.prepared : job.done) : item.progress
    return { index, name: item.name, bytes: job?.size || item.size || 0, running, status, done }
  }).filter(row => !props.compact || row.running)
})
</script>

<template>
  <section class="batch" :class="{ compact }">
    <div class="batch-heading">
      <button v-if="collapsible && batch.running" type="button" class="expand" :aria-expanded="expanded" @click="expanded = !expanded">
        <component :is="expanded ? ChevronDown : ChevronRight" :size="16" />
        <strong>{{ peerName }}</strong>
      </button>
      <strong v-else-if="peerName">{{ peerName }}</strong>
      <span v-if="batch.running">{{ t('batchActivity', { active: summary.active, saved: summary.saved, count: summary.count }) }}</span>
      <span v-else>{{ t('batchFailed', { n: summary.count - summary.saved }) }}</span>
      <button v-if="!batch.running || collapsed || summary.count > 1" type="button" class="win-soft-btn" @click="batch.running ? $emit('stop', batch.id!) : $emit('retry', batch.peer)">
        {{ t(batch.running ? 'stopAll' : 'retryFailed') }}
      </button>
    </div>
    <template v-if="batch.running">
      <div class="meter"><div :style="{ width: summary.percent + '%' }" /></div>
      <div class="batch-stats">
        <span>{{ summary.percent }}% · {{ size(summary.doneBytes) }} / {{ size(summary.totalBytes) }}</span>
        <span v-if="telemetry">{{ telemetry }}</span>
      </div>
      <div v-if="!collapsed" class="batch-items">
        <div class="group-card">
          <TransferCard v-for="row in rows" :key="row.index"
            :name="row.name" :bytes="row.bytes" :status="row.status" :incoming="false"
            :active="row.running" :done-bytes="row.done"
            @cancel="$emit('cancelItem', batch.id!, row.index)"
          />
        </div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.batch { display: flex; flex: 1; flex-direction: column; min-height: 0; padding: 18px 4px 0; gap: 12px; }
.batch.compact { flex: none; margin-bottom: 16px; padding: 0; }
.batch-heading, .batch-stats { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; font-size: 13px; color: var(--win-ink); }
.batch-heading .expand { display: inline-flex; align-items: center; gap: 6px; padding: 4px 0; color: inherit; font-size: inherit; background: none; border: 0; }
.expand svg { flex: none; }
.batch-heading > strong, .batch-heading .expand { max-width: 40%; }
.batch-heading strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.batch-heading .win-soft-btn { margin-left: auto; }
.batch-stats { justify-content: space-between; color: var(--win-ink-2); font-size: 12px; font-variant-numeric: tabular-nums; }
.meter { background: var(--win-line-strong); border-radius: 4px; height: 5px; flex-shrink: 0; overflow: hidden; }
.meter > div { background: var(--win-accent); height: 100%; transition: width 150ms; }
.batch-items { min-height: 0; overflow-y: auto; padding-bottom: 8px; }
.compact .batch-items { max-height: 320px; }
</style>
