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
</script>
<template>
  <div class="batch">
    <div class="flex items-center gap-2">
      <button class="rowmain" :aria-expanded="open" @click="open = !open">
        <span class="info">
          <b>{{
            batch.running
              ? active?.name || t('status.packing')
              : t('batchResult', { ok: done - problems.length, n: batch.items.length })
          }}</b>
          <small v-if="batch.running">{{
            t('batchProgress', {
              n: Math.min(done + 1, batch.items.length),
              total: batch.items.length,
            })
          }}</small>
          <small v-else-if="problems.length" class="danger">{{
            t('batchFailed', { n: problems.length })
          }}</small> </span
        ><component :is="open ? ChevronUp : ChevronDown" />
      </button>
      <button v-if="batch.running" class="icon" :title="t('stopAll')" @click="$emit('stop')">
        <Square />
      </button>
      <template v-else>
        <button v-if="retry" class="icon" :title="t('retryFailed')" @click="$emit('retry')">
          <RefreshCw />
        </button>
        <button class="icon" :title="t('close')" @click="$emit('clear')"><X /></button>
      </template>
    </div>
    <progress
      v-if="batch.running"
      :aria-label="t('overall')"
      :value="done + (active ? fraction || 0 : 0)"
      :max="batch.items.length"
    />
    <div v-if="open" class="batch-list">
      <div class="flex gap-2" v-for="(item, index) in batch.items" :key="index">
        <span class="info"
          ><b>{{ item.name }}</b
          ><small v-if="item.error" class="danger">{{ t('error.' + item.error) }}</small></span
        >
        <span>{{ t('status.' + item.status) }}</span>
      </div>
    </div>
  </div>
</template>
<style scoped>
.batch {
  padding: 6px 12px;
  background: var(--tint);
  border-radius: var(--radius);
  margin-block: 6px;
  font-size: 13px;
}
.batch-list {
  max-height: min(118px, 18dvh);
  overflow: auto;
}
.batch-list > div {
  border-top: 1px solid var(--line);
  padding-block: 6px;
}
.batch-list small {
  white-space: normal;
}
.batch progress {
  display: block;
  margin-bottom: 6px;
}
</style>
