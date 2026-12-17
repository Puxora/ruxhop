<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowDownLeft, ArrowUpRight, Download, FolderOpen, Trash2, X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { size as formatSize } from '../i18n'

const props = defineProps<{
  name: string
  peerName?: string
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
  save: []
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

const isAbnormal = computed(
  () => !props.active && props.status !== 'done',
)

const isDangerStatus = computed(
  () => props.status === 'failed' || props.status === 'denied',
)

const isMutedStatus = computed(() => isAbnormal.value && !isDangerStatus.value)

const showStatusBadge = computed(() => props.active || isAbnormal.value)

const statusTone = computed(() => {
  if (props.active) return 'is-active'
  if (isDangerStatus.value) return 'is-danger'
  return 'is-muted'
})
</script>

<template>
  <article class="transfer-row" :class="{ 'is-abnormal': isAbnormal }">
    <div class="transfer-main">
      <div
        class="transfer-icon"
        :class="{
          'is-in': incoming && !isDangerStatus && !isMutedStatus,
          'is-out': !incoming && !isDangerStatus && !isMutedStatus,
          'is-muted': isMutedStatus,
          'is-danger': isDangerStatus,
        }"
      >
        <component :is="incoming ? ArrowDownLeft : ArrowUpRight" />
      </div>

      <div class="info transfer-info">
        <div class="transfer-head">
          <AppTooltip :content="name" only-when-truncated block class="transfer-name-wrap">
            <span class="transfer-name">{{ name }}</span>
          </AppTooltip>
          <span v-if="showStatusBadge" class="status-tag" :class="statusTone">
            {{ t('status.' + status) }}
          </span>
        </div>

        <div class="transfer-meta">
          <AppTooltip v-if="peerName" :content="peerName" only-when-truncated class="meta-peer-wrap">
            <span class="meta-peer">
              {{ t(incoming ? 'fromPeer' : 'toPeer', { name: peerName }) }}
            </span>
          </AppTooltip>
          <span v-if="peerName" class="meta-sep" aria-hidden="true">·</span>
          <span class="meta-num">{{ sizeSummary }}</span>
          <span v-if="!active && timeLabel" class="meta-sep" aria-hidden="true">·</span>
          <span v-if="!active && timeLabel" class="meta-num">{{ timeLabel }}</span>
        </div>
      </div>

      <div class="transfer-actions">
        <AppTooltip v-if="active" :content="t('cancel')">
          <button
            type="button"
            class="icon-btn is-danger"
            :aria-label="t('cancel')"
            @click="$emit('cancel')"
          >
            <X />
          </button>
        </AppTooltip>

        <template v-else>
          <AppTooltip v-if="canReveal" :content="t('reveal')">
            <button
              type="button"
              class="icon-btn"
              :aria-label="t('reveal')"
              @click="$emit('reveal')"
            >
              <FolderOpen />
            </button>
          </AppTooltip>

          <AppTooltip v-else-if="downloadUrl" :content="t('download')">
            <button type="button" class="icon-btn" :aria-label="t('download')" @click="$emit('save')">
              <Download />
            </button>
          </AppTooltip>

          <AppTooltip v-if="canDelete" :content="t('deleteRecord')">
            <button
              type="button"
              class="icon-btn is-danger"
              :aria-label="t('deleteRecord')"
              @click="$emit('remove')"
            >
              <Trash2 />
            </button>
          </AppTooltip>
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
.transfer-row {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 11px 10px 11px 13px;
  min-width: 0;
  transition: background 0.16s ease;
}

.transfer-row + .transfer-row {
  border-top: 1px solid var(--line);
}

.transfer-row:hover {
  background: var(--surface-hover);
}

.transfer-main {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
}

.transfer-icon {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
}

.transfer-icon .lucide {
  width: 16px;
  height: 16px;
}

.transfer-icon.is-in {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.transfer-icon.is-muted {
  background: var(--surface-subtle);
  color: var(--muted);
}

.transfer-icon.is-danger {
  background: var(--danger-soft);
  color: var(--danger);
}

.transfer-info {
  gap: 3px;
}

.transfer-head {
  display: flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
}

.transfer-name-wrap {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
}

.transfer-name {
  display: block;
  width: 100%;
  font-size: 13.5px;
  font-weight: 560;
  letter-spacing: -0.01em;
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.transfer-row.is-abnormal .transfer-name {
  color: var(--ink-secondary);
}

.transfer-meta {
  display: flex;
  align-items: center;
  flex-wrap: nowrap;
  gap: 5px;
  font-size: 11.5px;
  color: var(--muted);
  min-width: 0;
}

.meta-peer-wrap {
  flex: 0 1 auto;
  min-width: 0;
}

.meta-peer {
  display: block;
  color: var(--ink-secondary);
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.meta-num {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.meta-sep {
  opacity: 0.55;
  flex-shrink: 0;
}

.status-tag {
  display: inline-flex;
  align-items: center;
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 560;
  line-height: 1.45;
  white-space: nowrap;
  flex-shrink: 0;
}

.status-tag.is-active {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.status-tag.is-danger {
  background: var(--danger-soft);
  color: var(--danger);
}

.status-tag.is-muted {
  background: var(--surface-subtle);
  color: var(--muted);
}

.transfer-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
  flex-shrink: 0;
  opacity: 0.56;
  transition: opacity 0.16s ease;
}

.transfer-row:hover .transfer-actions,
.transfer-row:focus-within .transfer-actions {
  opacity: 1;
}

.transfer-progress {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 45px;
}

.progress-pct {
  font-size: 11px;
  font-weight: 580;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  min-width: 32px;
  text-align: right;
  flex-shrink: 0;
}
</style>
