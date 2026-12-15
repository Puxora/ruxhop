<script setup lang="ts">
import { moveSegment } from '../utils/segmentKeys'
import { computed } from 'vue'

export interface SwitchOption<T extends string = string> {
  value: T
  label: string
}

const props = defineProps<{
  modelValue: string
  options: SwitchOption[]
  label: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const activeIndex = computed(() => {
  const idx = props.options.findIndex((o) => o.value === props.modelValue)
  return idx >= 0 ? idx : 0
})
</script>

<template>
  <div
    class="smooth-switch" @keydown="moveSegment"
    role="radiogroup"
    :aria-label="label"
    :style="{
      '--count': options.length,
      '--active': activeIndex,
    }"
  >
    <span class="smooth-thumb" aria-hidden="true" />
    <button
      v-for="opt in options"
      :key="opt.value" :tabindex="opt.value === modelValue ? 0 : -1"
      type="button"
      role="radio"
      class="smooth-option"
      :class="{ 'is-active': modelValue === opt.value }"
      :aria-checked="modelValue === opt.value"
      @click="emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>

<style scoped>
.smooth-switch {
  position: relative;
  display: grid;
  grid-template-columns: repeat(var(--count), minmax(0, 1fr));
  padding: 3px;
  border-radius: 999px;
  background: var(--surface-subtle);
  flex-shrink: 0;
  user-select: none;
}

.smooth-thumb {
  position: absolute;
  top: 3px;
  bottom: 3px;
  left: 3px;
  width: calc((100% - 6px) / var(--count));
  border-radius: 999px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-xs);
  transform: translateX(calc(var(--active) * 100%));
  transition: transform 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  pointer-events: none;
}

.smooth-option {
  position: relative;
  z-index: 1;
  height: 26px;
  padding: 0 11px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 520;
  color: var(--muted);
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: color 0.2s ease;
}

.smooth-option:hover:not(.is-active) {
  color: var(--ink-secondary);
}

.smooth-option.is-active {
  color: var(--ink);
  font-weight: 600;
}

.smooth-option:active {
  transform: none;
}
</style>
