<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { X, ChevronDown, ChevronUp, RefreshCw, Square } from 'lucide-vue-next'
import type { Batch } from './account'

const props = defineProps<{ batch: Batch; fraction?: number }>()
defineEmits<{ stop: []; retry: []; clear: [] }>()

const { t } = useI18n()
const open = ref(false)

const remaining = computed(
  () => props.batch.items.filter((i) => i.status === 'queued' || i.status === 'sending').length,
)
const problems = computed(() =>
  props.batch.items.filter((i) => ['failed', 'cancelled', 'denied'].includes(i.status)),
)
const retry = computed(() => problems.value.some((i) => i.status !== 'denied'))
const active = computed(() => props.batch.items.find((i) => i.status === 'sending'))
const done = computed(() => props.batch.items.length - remaining.value)
const percent = computed(() => {
  const total = props.batch.items.length || 1
  const current = done.value + (active.value ? props.fraction || 0 : 0)
  return Math.min(100, Math.max(0, Math.round((current / total) * 100)))
})

function statusTone(status: string) {
  if (status === 'done') return 'is-done'
  if (status === 'sending') return 'is-active'
  if (status === 'failed' || status === 'denied') return 'is-danger'
  return ''
}
</script>

<template>
  <div class="batch-card">
    <div class="batch-head">
      <button type="button" class="batch-toggle" :aria-expanded="open" @click="open = !open">
        <span class="info">
          <span class="info-title">{{
            batch.running
              ? active?.name || t('status.packing')
              : t('batchResult', { ok: done - problems.length, n: batch.items.length })
          }}</span>
          <span v-if="batch.running" class="info-sub">{{
            t('batchProgress', {
              n: Math.min(done + 1, batch.items.length),
              total: batch.items.length,
            })
          }}</span>
          <span v-else-if="problems.length" class="info-sub danger-text">{{
            t('batchFailed', { n: problems.length })
          }}</span>
        </span>
        <component :is="open ? ChevronUp : ChevronDown" class="batch-chevron" />
      </button>

      <div class="batch-actions">
        <button
          v-if="batch.running"
          type="button"
          class="icon-btn is-danger"
          :title="t('stopAll')"
          @click="$emit('stop')"
        >
          <Square />
        </button>
        <template v-else>
          <button
            v-if="retry"
            type="button"
            class="icon-btn"
            :title="t('retryFailed')"
            @click="$emit('retry')"
          >
            <RefreshCw />
          </button>
          <button type="button" class="icon-btn" :title="t('close')" @click="$emit('clear')">
            <X />
          </button>
        </template>
      </div>
    </div>

    <div v-if="batch.running" class="progress-track" :aria-label="t('overall')">
      <div class="progress-fill" :style="{ width: `${percent}%` }" />
    </div>

    <div v-if="open" class="batch-list">
      <div v-for="(item, index) in batch.items" :key="index" class="batch-item">
        <div class="info">
          <span class="info-title">{{ item.name }}</span>
          <span v-if="item.error" class="info-sub danger-text">{{ t('error.' + item.error) }}</span>
        </div>
        <span class="pill" :class="statusTone(item.status)">{{ t('status.' + item.status) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.batch-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 9px 11px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  box-shadow: var(--shadow-xs);
}

.batch-head {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.batch-toggle {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 4px;
  border-radius: var(--radius-sm);
}

.batch-toggle:hover {
  background: var(--surface-subtle);
}

.batch-chevron {
  color: var(--muted);
}

.batch-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.batch-list {
  max-height: min(132px, 20dvh);
  overflow-y: auto;
  border-top: 1px solid var(--line);
  padding-top: 4px;
}

.batch-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 2px;
}

.batch-item + .batch-item {
  border-top: 1px solid var(--line);
}
</style>
