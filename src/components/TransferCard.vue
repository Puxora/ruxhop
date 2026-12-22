<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowDownLeft,
  ArrowUpRight,
  Check,
  Copy,
  Download,
  FolderOpen,
  Link2,
  MoreHorizontal,
  Trash2,
  X,
} from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { size as formatSize } from '../i18n'
import { formatMiddleEllipsis } from '../utils/format'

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
  canCopyImage?: boolean
  canCopyPath?: boolean
  downloadUrl?: string
  canDelete?: boolean
  batchItem?: boolean
}>()

const emit = defineEmits<{
  reveal: []
  save: []
  remove: []
  cancel: []
  copyImage: []
  copyPath: []
}>()

const { t } = useI18n()

const menuOpen = ref(false)
const menuTrigger = ref<HTMLButtonElement | null>(null)
const menuEl = ref<HTMLDivElement | null>(null)
const menuStyle = ref<{ top: string; left: string }>({ top: '0px', left: '0px' })
const copiedJustNow = ref(false)
let copyFeedbackTimer = 0

const isQueued = computed(() => Boolean(props.active) && props.status === 'queued')
const isTransferring = computed(() => Boolean(props.active) && !isQueued.value)
const isDoneInBatch = computed(() => Boolean(props.batchItem) && !props.active && props.status === 'done')

const percent = computed(() => {
  if (!isTransferring.value) return 0
  const total = props.bytes || 1
  return Math.min(100, Math.max(0, Math.round(((props.doneBytes || 0) / total) * 100)))
})

const displayName = computed(() =>
  props.name.length > 38 ? formatMiddleEllipsis(props.name, 20, 14) : props.name,
)

const sizeSummary = computed(() => {
  if (isTransferring.value && props.bytes > 0) {
    return `${formatSize(props.doneBytes || 0)} / ${formatSize(props.bytes)}`
  }
  return formatSize(props.bytes)
})

const inlinePhaseLabel = computed(() => {
  if (isQueued.value) return t('status.queued')
  if (
    isTransferring.value
    && props.status !== 'sending'
    && props.status !== 'receiving'
  ) {
    return t('status.' + props.status)
  }
  return ''
})

const isAbnormal = computed(
  () => !props.active && props.status !== 'done',
)

const isDangerStatus = computed(
  () => props.status === 'failed' || props.status === 'denied',
)

const isWarningStatus = computed(
  () => !props.active && props.status === 'cancelled',
)

const statusTone = computed(() => {
  if (isDangerStatus.value) return 'is-danger'
  if (isWarningStatus.value) return 'is-warning'
  return 'is-muted'
})

interface OverflowAction {
  key: 'copyPath' | 'reveal' | 'save' | 'remove'
  label: string
  icon: typeof Copy
  danger?: boolean
  run: () => void
}

const menuItems = computed<OverflowAction[]>(() => {
  if (props.active) return []
  const items: OverflowAction[] = []
  if (props.canCopyPath) {
    items.push({
      key: 'copyPath',
      label: t('copyPath'),
      icon: Link2,
      run: () => emit('copyPath'),
    })
  }
  if (props.canReveal) {
    items.push({
      key: 'reveal',
      label: t('reveal'),
      icon: FolderOpen,
      run: () => emit('reveal'),
    })
  } else if (props.downloadUrl) {
    items.push({
      key: 'save',
      label: t('download'),
      icon: Download,
      run: () => emit('save'),
    })
  }
  if (props.canDelete) {
    items.push({
      key: 'remove',
      label: t('deleteRecord'),
      icon: Trash2,
      danger: true,
      run: () => emit('remove'),
    })
  }
  return items
})

function closeMenu() {
  if (!menuOpen.value) return
  menuOpen.value = false
  window.removeEventListener('pointerdown', handleOutsidePointer, true)
  window.removeEventListener('keydown', handleEscape)
  window.removeEventListener('scroll', closeMenu, true)
  window.removeEventListener('resize', closeMenu)
}

function handleOutsidePointer(event: PointerEvent) {
  const target = event.target as Node | null
  if (!target) return
  if (menuEl.value?.contains(target) || menuTrigger.value?.contains(target)) return
  closeMenu()
}

function handleEscape(event: KeyboardEvent) {
  if (event.key === 'Escape') closeMenu()
}

async function toggleMenu() {
  if (menuOpen.value) {
    closeMenu()
    return
  }
  const trigger = menuTrigger.value
  if (!trigger) return
  menuOpen.value = true
  await nextTick()
  const rect = trigger.getBoundingClientRect()
  const popupWidth = menuEl.value?.offsetWidth || 168
  const popupHeight = menuEl.value?.offsetHeight || 140
  const margin = 10
  const openAbove = rect.bottom + popupHeight + margin > window.innerHeight
  const top = openAbove
    ? Math.max(margin, rect.top - popupHeight - 6)
    : Math.min(window.innerHeight - popupHeight - margin, rect.bottom + 6)
  const left = Math.min(
    window.innerWidth - popupWidth - margin,
    Math.max(margin, rect.right - popupWidth),
  )
  menuStyle.value = { top: `${top}px`, left: `${left}px` }
  window.addEventListener('pointerdown', handleOutsidePointer, true)
  window.addEventListener('keydown', handleEscape)
  window.addEventListener('scroll', closeMenu, true)
  window.addEventListener('resize', closeMenu)
}

function selectMenuItem(item: OverflowAction) {
  closeMenu()
  item.run()
}

function handleQuickCopyImage() {
  emit('copyImage')
  copiedJustNow.value = true
  window.clearTimeout(copyFeedbackTimer)
  copyFeedbackTimer = window.setTimeout(() => {
    copiedJustNow.value = false
  }, 1600)
}

onBeforeUnmount(() => {
  closeMenu()
  window.clearTimeout(copyFeedbackTimer)
})
</script>

<template>
  <article
    class="transfer-row"
    :class="{
      'is-abnormal': isAbnormal,
      'is-queued': isQueued,
      'is-batch-done': isDoneInBatch,
      'is-menu-open': menuOpen,
    }"
  >
    <div class="transfer-main">
      <div
        class="transfer-icon"
        :class="{
          'is-in': incoming && !isDoneInBatch,
          'is-done': isDoneInBatch,
        }"
      >
        <Check v-if="isDoneInBatch" />
        <component v-else :is="incoming ? ArrowDownLeft : ArrowUpRight" />
      </div>

      <div class="info transfer-info">
        <div class="transfer-head">
          <AppTooltip :content="name" :only-when-truncated="displayName === name" class="transfer-name-wrap">
            <span class="transfer-name">{{ displayName }}</span>
          </AppTooltip>
          <span v-if="isAbnormal" class="status-tag" :class="statusTone">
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
          <template v-if="inlinePhaseLabel">
            <span class="meta-sep" aria-hidden="true">·</span>
            <span class="meta-phase">{{ inlinePhaseLabel }}</span>
          </template>
          <template v-else-if="!active && timeLabel">
            <span class="meta-sep" aria-hidden="true">·</span>
            <span class="meta-num">{{ timeLabel }}</span>
          </template>
        </div>
      </div>

      <div class="transfer-actions">
        <template v-if="active">
          <span v-if="isTransferring" class="transfer-pct-inline">{{ percent }}%</span>
          <AppTooltip :content="t('cancel')">
            <button
              type="button"
              class="row-action-btn is-danger"
              :aria-label="t('cancel')"
              @click="emit('cancel')"
            >
              <X />
            </button>
          </AppTooltip>
        </template>

        <template v-else>
          <AppTooltip v-if="canCopyImage" :content="t('copyImage')">
            <button
              type="button"
              class="row-action-btn"
              :class="{ 'is-copied': copiedJustNow }"
              :aria-label="t('copyImage')"
              @click="handleQuickCopyImage"
            >
              <Check v-if="copiedJustNow" />
              <Copy v-else />
            </button>
          </AppTooltip>

          <AppTooltip v-if="menuItems.length" :content="t('moreActions')">
            <button
              ref="menuTrigger"
              type="button"
              class="row-action-btn"
              :class="{ 'is-open': menuOpen }"
              :aria-label="t('moreActions')"
              :aria-expanded="menuOpen"
              aria-haspopup="menu"
              @click="toggleMenu"
            >
              <MoreHorizontal />
            </button>
          </AppTooltip>
        </template>
      </div>
    </div>

    <div v-if="isTransferring" class="transfer-progress">
      <div class="row-progress-track">
        <div class="row-progress-fill" :style="{ width: `${percent}%` }" />
      </div>
    </div>

    <Teleport to="body">
      <div
        v-if="menuOpen"
        ref="menuEl"
        class="transfer-overflow-menu"
        role="menu"
        :style="menuStyle"
      >
        <button
          v-for="item in menuItems"
          :key="item.key"
          type="button"
          class="transfer-overflow-item"
          :class="{ 'is-danger': item.danger }"
          role="menuitem"
          @click="selectMenuItem(item)"
        >
          <component :is="item.icon" class="transfer-overflow-icon" />
          <span>{{ item.label }}</span>
        </button>
      </div>
    </Teleport>
  </article>
</template>

<style scoped>
.transfer-row {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 11px 12px 11px 14px;
  min-width: 0;
  transition: background 0.16s ease;
}

.transfer-row.is-queued,
.transfer-row.is-batch-done {
  padding-top: 9px;
  padding-bottom: 9px;
}

.transfer-row.is-batch-done {
  opacity: 0.68;
}

.transfer-row + .transfer-row {
  border-top: 1px solid var(--win-line, var(--line));
}

.transfer-row:hover,
.transfer-row.is-menu-open {
  background: var(--win-card-hover, var(--surface-hover));
}

.transfer-main {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
}

.transfer-icon {
  width: 32px;
  height: 32px;
  border-radius: 9px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  background: var(--win-card, var(--surface-subtle));
  color: var(--win-ink-2, var(--ink-secondary));
}

.transfer-icon .lucide {
  width: 15px;
  height: 15px;
}

.transfer-icon.is-in {
  background: var(--win-accent-soft, var(--brand-soft));
  color: var(--win-accent, var(--brand-text));
}

.transfer-icon.is-done {
  background: var(--win-online-soft, var(--surface-subtle));
  color: var(--win-online, var(--ink-secondary));
}

.transfer-info {
  gap: 2px;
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
  min-width: 0;
  font-size: 13.5px;
  font-weight: 560;
  letter-spacing: -0.01em;
  color: var(--win-ink, var(--ink));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.transfer-row.is-abnormal .transfer-name,
.transfer-row.is-queued .transfer-name {
  color: var(--win-ink-2, var(--ink-secondary));
}

.transfer-meta {
  display: flex;
  align-items: center;
  flex-wrap: nowrap;
  gap: 5px;
  font-size: 11.5px;
  color: var(--win-ink-3, var(--muted));
  min-width: 0;
}

.meta-peer-wrap {
  flex: 0 1 auto;
  min-width: 0;
}

.meta-peer {
  display: block;
  color: var(--win-ink-2, var(--ink-secondary));
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.meta-num,
.meta-phase {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.meta-sep {
  opacity: 0.5;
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

.status-tag.is-warning {
  background: var(--warning-soft);
  color: var(--warning);
}

.status-tag.is-danger {
  background: var(--win-danger-soft, var(--danger-soft));
  color: var(--win-danger, var(--danger));
}

.status-tag.is-muted {
  background: var(--win-card, var(--surface-subtle));
  color: var(--win-ink-3, var(--muted));
}

.transfer-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  flex-shrink: 0;
}

.transfer-pct-inline {
  font-size: 12px;
  font-weight: 580;
  color: var(--win-ink-2, var(--ink-secondary));
  font-variant-numeric: tabular-nums;
  min-width: 34px;
  text-align: right;
  margin-right: 2px;
}

.row-action-btn {
  width: 28px;
  height: 28px;
  border-radius: 8px;
  border: 0;
  background: transparent;
  color: var(--win-ink-2, var(--ink-secondary));
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  padding: 0;
  opacity: 0.72;
  transition: background 0.14s ease, color 0.14s ease, opacity 0.14s ease;
}

.row-action-btn svg {
  width: 15px;
  height: 15px;
}

.transfer-row:hover .row-action-btn,
.transfer-row:focus-within .row-action-btn,
.row-action-btn.is-open,
.row-action-btn.is-copied {
  opacity: 1;
}

.row-action-btn:hover,
.row-action-btn.is-open {
  background: var(--win-line-strong, var(--surface-subtle));
  color: var(--win-ink, var(--ink));
}

.row-action-btn.is-danger:hover {
  background: var(--win-danger-soft, var(--danger-soft));
  color: var(--win-danger, var(--danger));
}

.row-action-btn.is-copied {
  color: var(--win-online, var(--brand));
}

.transfer-progress {
  padding-left: 43px;
  padding-right: 4px;
}

.row-progress-track {
  height: 3px;
  width: 100%;
  border-radius: 999px;
  background: var(--win-line-strong, var(--line));
  overflow: hidden;
}

.row-progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--win-accent, var(--brand));
  transition: width 150ms ease;
}
</style>

<style>
.transfer-overflow-menu {
  position: fixed;
  z-index: 2600;
  min-width: 164px;
  padding: 5px;
  border-radius: 12px;
  background: var(--win-canvas-bg, var(--surface-elevated));
  border: 1px solid var(--win-line-strong, var(--line));
  box-shadow: 0 12px 32px rgba(15, 23, 42, 0.14), 0 2px 6px rgba(15, 23, 42, 0.06);
  display: flex;
  flex-direction: column;
  gap: 2px;
}

[data-theme="dark"] .transfer-overflow-menu {
  background: var(--win-card, var(--surface-elevated));
  box-shadow: 0 16px 36px rgba(0, 0, 0, 0.45);
}

.transfer-overflow-item {
  width: 100%;
  border: 0;
  background: transparent;
  color: var(--win-ink, var(--ink));
  font-size: 13px;
  font-weight: 500;
  padding: 8px 10px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  gap: 9px;
  cursor: pointer;
  text-align: left;
  transition: background 0.12s ease, color 0.12s ease;
}

.transfer-overflow-item:hover {
  background: var(--win-card-hover, var(--surface-hover));
}

.transfer-overflow-item.is-danger {
  color: var(--win-danger, var(--danger));
}

.transfer-overflow-item.is-danger:hover {
  background: var(--win-danger-soft, var(--danger-soft));
}

.transfer-overflow-icon {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
  opacity: 0.86;
}
</style>
