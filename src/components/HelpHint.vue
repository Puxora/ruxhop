<script setup lang="ts">
import { CircleHelp } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'

withDefaults(
  defineProps<{
    content?: string
    align?: 'center' | 'start'
    breakAll?: boolean
  }>(),
  {
    content: '',
    align: 'start',
    breakAll: false,
  },
)
</script>

<template>
  <AppTooltip
    v-if="content"
    :content="content"
    :align="align"
    :break-all="breakAll"
    :delay="160"
  >
    <span
      class="help-hint"
      aria-hidden="true"
      @click.stop
      @pointerdown.stop
    >
      <CircleHelp />
    </span>
  </AppTooltip>
</template>

<style scoped>
.help-hint {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 999px;
  color: var(--muted);
  opacity: 0.68;
  flex-shrink: 0;
  cursor: help;
  transition: opacity 140ms ease, color 140ms ease, background-color 140ms ease;
}

.help-hint:hover {
  opacity: 1;
  color: var(--ink-secondary);
  background: var(--surface-hover);
}

.help-hint :deep(svg) {
  width: 13px;
  height: 13px;
  stroke-width: 1.9;
}
</style>
