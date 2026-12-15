<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { X, ChevronDown, ChevronUp, RefreshCw } from 'lucide-vue-next'
import type { Batch } from './account'
import { size as formatSize } from './i18n'

const props = defineProps<{
  batch: Batch
  fraction?: number
  phase?: string
  doneBytes?: number
  totalBytes?: number
}>()

defineEmits<{ stop: []; retry: []; clear: [] }>()

const { t } = useI18n()
const open = ref(false)

const isMulti = computed(() => props.batch.items.length > 1)
const singleItem = computed(() => props.batch.items[0])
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
  if (!isMulti.value) {
    return Math.min(100, Math.max(0, Math.round((props.fraction || 0) * 100)))
  }
  const total = props.batch.items.length || 1
  const current = done.value + (active.value ? props.fraction || 0 : 0)
  return Math.min(100, Math.max(0, Math.round((current / total) * 100)))
})

const titleText = computed(() => {
  if (props.batch.running) return active.value?.name || t('status.packing')
  if (!isMulti.value && singleItem.value) return singleItem.value.name
  return t('batchResult', { ok: done.value - problems.value.length, n: props.batch.items.length })
})

const statusLabel = computed(() => {
  if (props.batch.running) {
    const label = t('status.' + (props.phase || 'sending'))
    return props.phase === 'connecting' || props.phase === 'waiting'
      ? label
      : `${label} · ${percent.value}%`
  }
  if (!isMulti.value && singleItem.value) {
    return t('status.' + singleItem.value.status)
  }
  if (problems.value.length) return t('batchFailed', { n: problems.value.length })
  return t('status.done')
})

const statusClass = computed(() => {
  if (props.batch.running) return 'is-active'
  if (problems.value.length) return 'is-danger'
  return 'is-done'
})

const subtitleText = computed(() => {
  if (props.batch.running) {
    const parts: string[] = []
    if (isMulti.value) {
      parts.push(
        t('batchProgress', {
          n: Math.min(done.value + 1, props.batch.items.length),
          total: props.batch.items.length,
        }),
      )
    }
    if (props.totalBytes && props.totalBytes > 0) {
      parts.push(`${formatSize(props.doneBytes || 0)} / ${formatSize(props.totalBytes)}`)
    }
    return parts.join(' · ')
  }
  if (!isMulti.value && singleItem.value?.error) {
    return t('error.' + singleItem.value.error)
  }
  return ''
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
      <component
        :is="isMulti ? 'button' : 'div'"
        :type="isMulti ? 'button' : undefined"
        class="batch-summary"
        :class="{ 'is-expandable': isMulti }"
        :aria-expanded="isMulti ? open : undefined"
        @click="isMulti && (open = !open)"
      >
        <div class="info">
          <div class="batch-title-row">
            <span class="info-title" :title="titleText">{{ titleText }}</span>
            <span class="pill" :class="statusClass">{{ statusLabel }}</span>
          </div>
          <span
            v-if="subtitleText"
            class="info-sub"
            :class="{ 'danger-text': !batch.running && problems.length > 0 }"
          >
            {{ subtitleText }}
          </span>
        </div>
        <component
          :is="open ? ChevronUp : ChevronDown"
          v-if="isMulti"
          class="batch-chevron"
        />
      </component>

      <div class="batch-actions">
        <button
          v-if="batch.running"
          type="button"
          class="icon-btn is-danger"
          :title="t('cancel')"
          @click="$emit('stop')"
        >
          <X />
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

    <div v-if="isMulti && open" class="batch-list">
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
  padding: 10px 12px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  box-shadow: var(--shadow-xs);
}

.batch-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.batch-summary {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0;
  border-radius: var(--radius-sm);
  text-align: left;
}

.batch-summary.is-expandable {
  padding: 2px 4px;
  margin: -2px -4px;
}

.batch-summary.is-expandable:hover {
  background: var(--surface-subtle);
}

.batch-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.batch-title-row .info-title {
  flex: 1 1 0;
  min-width: 0;
}

.batch-chevron {
  color: var(--muted);
  flex-shrink: 0;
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
