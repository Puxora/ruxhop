<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Download, FileDown, FileUp, FolderOpen, Trash2, X } from 'lucide-vue-next'
import { size as formatSize } from '../i18n'

const props = defineProps<{
  name: string
  bytes: number
  timeLabel?: string
  status: string
  incoming: boolean
  active?: boolean
  doneBytes?: number
  canReveal?: boolean
  downloadUrl?: string
  canDelete?: boolean
}>()

defineEmits<{
  reveal: []
  remove: []
  cancel: []
}>()

const { t } = useI18n()

const percent = computed(() => {
  if (!props.active) return 0
  const total = props.bytes || 1
  return Math.min(100, Math.max(0, Math.round(((props.doneBytes || 0) / total) * 100)))
})

const sizeSummary = computed(() => {
  if (props.active && props.bytes > 0) {
    return `${formatSize(props.doneBytes || 0)} / ${formatSize(props.bytes)}`
  }
  return formatSize(props.bytes)
})

const pillTone = computed(() => {
  if (props.active) return 'is-active'
  if (props.status === 'done') return 'is-done'
  if (props.status === 'failed' || props.status === 'denied') return 'is-danger'
  return ''
})
</script>

<template>
  <article class="transfer-card">
    <div class="transfer-top">
      <div class="transfer-icon" :class="incoming ? 'is-in' : 'is-out'">
        <component :is="incoming ? FileDown : FileUp" />
      </div>

      <div class="info">
        <span class="info-title" :title="name">{{ name }}</span>
        <div class="transfer-meta">
          <span>{{ sizeSummary }}</span>
          <span v-if="!active && timeLabel">· {{ timeLabel }}</span>
          <span class="pill" :class="pillTone">{{ t('status.' + status) }}</span>
        </div>
      </div>

      <div class="transfer-actions">
        <button
          v-if="active"
          type="button"
          class="icon-btn is-danger"
          :title="t('cancel')"
          @click="$emit('cancel')"
        >
          <X />
        </button>

        <template v-else>
          <button
            v-if="canReveal"
            type="button"
            class="icon-btn"
            :title="t('reveal')"
            @click="$emit('reveal')"
          >
            <FolderOpen />
          </button>

          <a
            v-else-if="downloadUrl"
            class="icon-btn"
            :download="name"
            :href="downloadUrl"
            :title="t('download')"
          >
            <Download />
          </a>

          <button
            v-if="canDelete"
            type="button"
            class="icon-btn is-danger"
            :title="t('deleteRecord')"
            @click="$emit('remove')"
          >
            <Trash2 />
          </button>
        </template>
      </div>
    </div>

    <div v-if="active" class="transfer-progress">
      <div class="progress-track">
        <div class="progress-fill" :style="{ width: `${percent}%` }" />
      </div>
      <span class="progress-pct">{{ percent }}%</span>
    </div>
  </article>
</template>

<style scoped>
.transfer-progress {
  display: flex;
  align-items: center;
  gap: 8px;
}

.progress-pct {
  font-size: 11.5px;
  font-weight: 580;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  min-width: 34px;
  text-align: right;
  flex-shrink: 0;
}
</style>
