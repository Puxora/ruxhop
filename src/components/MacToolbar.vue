<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ChevronLeft } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { startWindowDrag } from '../chrome'

defineProps<{
  title?: string
  subtitle?: string
  showBack?: boolean
  backLabel?: string
  divider?: boolean
}>()

const emit = defineEmits<{
  back: []
}>()

const { t } = useI18n()
</script>

<template>
  <header
    class="mac-toolbar window-drag-region"
    :class="{ 'has-divider': divider !== false }"
    @mousedown="startWindowDrag"
  >
    <div class="mac-toolbar-lead">
      <AppTooltip v-if="showBack" :content="t('back')" placement="bottom">
        <button
          type="button"
          class="mac-back-btn"
          :aria-label="t('back')"
          @click="emit('back')"
        >
          <ChevronLeft />
          <span>{{ backLabel || t('back') }}</span>
        </button>
      </AppTooltip>

      <div v-else class="mac-toolbar-heading">
        <h1 v-if="title" class="mac-toolbar-title">{{ title }}</h1>
        <span v-if="subtitle" class="mac-toolbar-sub">{{ subtitle }}</span>
      </div>
    </div>

    <div class="drag-spacer" />

    <div class="mac-toolbar-actions">
      <slot name="actions" />
    </div>
  </header>
</template>

<style scoped>
.mac-toolbar {
  height: 52px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 18px;
  background: var(--surface);
  user-select: none;
  z-index: 4;
}

.mac-toolbar.has-divider {
  border-bottom: 1px solid var(--line);
}

.mac-toolbar-lead {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-shrink: 1;
}

.mac-toolbar-heading {
  display: flex;
  align-items: baseline;
  gap: 9px;
  min-width: 0;
}

.mac-toolbar-title {
  margin: 0;
  font-size: 15px;
  font-weight: 620;
  letter-spacing: -0.02em;
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mac-toolbar-sub {
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mac-back-btn {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 28px;
  padding: 0 10px 0 6px;
  border-radius: 8px;
  font-size: 13px;
  font-weight: 550;
  color: var(--ink-secondary);
}

.mac-back-btn .lucide {
  width: 15.5px;
  height: 15.5px;
}

.mac-back-btn:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.mac-toolbar-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}
</style>
