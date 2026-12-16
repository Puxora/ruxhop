<script setup lang="ts">
import { moveSegment } from '../utils/segmentKeys'
import { computed, type Component } from 'vue'

export interface TabItem {
  key: string
  label: string
  icon?: Component
  badge?: number
}

const props = defineProps<{
  modelValue: string
  tabs: TabItem[]
  label: string
}>()

const emit = defineEmits<{
  'update:modelValue': [key: string]
}>()

const activeIndex = computed(() => {
  const idx = props.tabs.findIndex((item) => item.key === props.modelValue)
  return idx >= 0 ? idx : 0
})
</script>

<template>
  <nav class="tab-bar" @keydown="moveSegment" :aria-label="label">
    <div
      class="tab-segment"
      :style="{
        '--tab-count': tabs.length,
        '--tab-active': activeIndex,
      }"
    >
      <span class="tab-thumb" aria-hidden="true" />
      <button
        v-for="tab in tabs"
        :key="tab.key" :tabindex="tab.key === modelValue ? 0 : -1"
        type="button"
        class="tab-btn"
        :class="{ 'is-active': modelValue === tab.key }"
        :aria-current="modelValue === tab.key ? 'page' : undefined"
        @click="emit('update:modelValue', tab.key)"
      >
        <component :is="tab.icon" v-if="tab.icon" />
        <span class="tab-label">{{ tab.label }}</span>
        <span v-if="tab.badge" class="tab-badge">{{ tab.badge }}</span>
      </button>
    </div>
  </nav>
</template>

<style scoped>
.tab-bar {
  flex-shrink: 0;
  padding: 2px var(--pad) 10px;
  background: var(--titlebar-bg);
  border-bottom: 1px solid var(--line);
  user-select: none;
}

.tab-segment {
  position: relative;
  display: grid;
  grid-template-columns: repeat(var(--tab-count), minmax(0, 1fr));
  width: 100%;
  padding: 3px;
  border-radius: 11px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
}

.tab-thumb {
  position: absolute;
  top: 3px;
  bottom: 3px;
  left: 3px;
  width: calc((100% - 6px) / var(--tab-count));
  border-radius: 8px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-xs);
  transform: translateX(calc(var(--tab-active) * 100%));
  transition: transform 0.24s cubic-bezier(0.22, 1, 0.36, 1);
  pointer-events: none;
}

.tab-btn {
  position: relative;
  z-index: 1;
  height: 30px;
  padding: 0 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 520;
  color: var(--muted);
  border-radius: 8px;
  white-space: nowrap;
  min-width: 0;
  transition: color 0.18s ease;
}

.tab-btn .lucide {
  width: 14.5px;
  height: 14.5px;
}

.tab-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.tab-btn:hover:not(.is-active) {
  color: var(--ink-secondary);
}

.tab-btn.is-active {
  color: var(--ink);
  font-weight: 590;
}

.tab-btn:active {
  transform: none;
}

.tab-badge {
  min-width: 16px;
  height: 16px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--brand);
  color: var(--on-brand);
  font-size: 10.5px;
  font-weight: 640;
  line-height: 16px;
  text-align: center;
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}
</style>
