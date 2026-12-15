<script setup lang="ts">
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
  <nav class="tab-bar" :aria-label="label">
    <div
      class="tab-track"
      :style="{
        '--tab-count': tabs.length,
        '--tab-active': activeIndex,
      }"
    >
      <button
        v-for="tab in tabs"
        :key="tab.key"
        type="button"
        class="tab-btn"
        :class="{ 'is-active': modelValue === tab.key }"
        :aria-current="modelValue === tab.key ? 'page' : undefined"
        @click="emit('update:modelValue', tab.key)"
      >
        <component :is="tab.icon" v-if="tab.icon" />
        <span>{{ tab.label }}</span>
        <span v-if="tab.badge" class="tab-badge">{{ tab.badge }}</span>
      </button>
      <div class="tab-indicator" aria-hidden="true">
        <span class="tab-indicator-bar" />
      </div>
    </div>
  </nav>
</template>

<style scoped>
.tab-bar {
  flex-shrink: 0;
  padding: 0 var(--pad);
  background: var(--titlebar-bg);
  border-bottom: 1px solid var(--line);
  user-select: none;
}

.tab-track {
  position: relative;
  display: grid;
  grid-template-columns: repeat(var(--tab-count), minmax(0, 1fr));
  width: 100%;
}

.tab-btn {
  height: 40px;
  padding: 0 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 13.5px;
  font-weight: 520;
  color: var(--muted);
  border-radius: 0;
  white-space: nowrap;
  min-width: 0;
  transition: color 0.18s ease;
}

.tab-btn .lucide {
  width: 15px;
  height: 15px;
}

.tab-btn span:not(.tab-badge) {
  overflow: hidden;
  text-overflow: ellipsis;
}

.tab-btn:hover:not(.is-active) {
  color: var(--ink);
}

.tab-btn.is-active {
  color: var(--brand-text);
  font-weight: 620;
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
  font-size: 11px;
  font-weight: 650;
  line-height: 16px;
  text-align: center;
  flex-shrink: 0;
}

.tab-indicator {
  position: absolute;
  bottom: -1px;
  left: 0;
  width: calc(100% / var(--tab-count));
  display: flex;
  justify-content: center;
  transform: translateX(calc(var(--tab-active) * 100%));
  transition: transform 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  pointer-events: none;
}

.tab-indicator-bar {
  width: 54%;
  max-width: 72px;
  height: 2px;
  border-radius: 2px 2px 0 0;
  background: var(--brand);
}
</style>
