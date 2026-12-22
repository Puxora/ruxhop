<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Batch } from '../account'
import type { Job } from '../desktop'
import { createSpeedTracker } from '../speed'
import { summarizeBatch } from '../utils/transfers'

const props = defineProps<{ batch?: Batch; jobs?: Job[]; peer: string }>()
const { t } = useI18n()
const tracker = createSpeedTracker()
const speed = ref('')

const stats = computed(() => {
  const jobs = props.jobs || []
  if (props.batch?.running) {
    const summary = summarizeBatch(props.batch, jobs)
    const item = props.batch.items[0]
    const job = jobs.find(
      (job) => !job.incoming && job.peer === props.peer && job.batch?.id === props.batch?.id,
    )
    const phase = summary.count === 1 ? job?.status || item?.phase || item?.status : undefined
    if (phase === 'hashing') {
      const prepared = job?.prepared || item?.progress || 0
      return {
        ...summary,
        direction: phase,
        percent: Math.floor((prepared * 100) / (job?.size || item?.size || 1)),
      }
    }
    return { ...summary, direction: phase || 'sending' }
  }
  const incoming = jobs.filter((job) => job.incoming && job.peer === props.peer)
  if (!incoming.length) return
  const doneBytes = incoming.reduce((sum, job) => sum + job.done, 0)
  const totalBytes = incoming.reduce((sum, job) => sum + job.size, 0)
  return {
    id: incoming[0]!.id,
    doneBytes,
    totalBytes,
    percent: Math.floor((doneBytes * 100) / (totalBytes || 1)),
    direction: 'receiving',
  }
})

watch(
  stats,
  (value) => {
    if (!value) return tracker.reset()
    speed.value = tracker.update(value.id || '', value.doneBytes, value.totalBytes).speedText
  },
  { immediate: true },
)
</script>

<template>
  <span v-if="stats" class="activity-pill">
    <span class="activity-pct">{{ t('status.' + stats.direction) }} {{ stats.percent }}%</span>
    <span v-if="speed" class="activity-speed">{{ speed }}</span>
  </span>
</template>

<style scoped>
.activity-pill {
  display: inline-flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 1px;
  padding: 4px 9px;
  border-radius: 10px;
  background: var(--win-accent-soft, var(--brand-soft));
  color: var(--win-accent, var(--brand-text));
  font-size: 11px;
  line-height: 1.25;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.activity-pct {
  font-weight: 620;
}

.activity-speed {
  font-size: 10.5px;
  font-weight: 500;
  opacity: 0.85;
}
</style>
