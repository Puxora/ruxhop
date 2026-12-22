<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search, X } from 'lucide-vue-next'
import type { DeviceFilterMode } from '../composables/useDeviceFilter'
import SmoothSwitch, { type SwitchOption } from './SmoothSwitch.vue'

defineProps<{
  open: boolean
  query: string
  mode: DeviceFilterMode
}>()

const emit = defineEmits<{
  'update:query': [value: string]
  'update:mode': [value: DeviceFilterMode]
  submit: []
  close: []
}>()

const { t } = useI18n()
const inputRef = ref<HTMLInputElement>()

const modeOptions = computed<SwitchOption<DeviceFilterMode>[]>(() => [
  { value: 'all', label: t('deviceFilterAll') },
  { value: 'online', label: t('deviceFilterOnline') },
])

function onInput(event: Event) {
  emit('update:query', (event.target as HTMLInputElement).value)
}

function onModeChange(value: string) {
  if (value === 'all' || value === 'online') {
    emit('update:mode', value)
  }
}

function clearQuery() {
  emit('update:query', '')
  inputRef.value?.focus()
}

function focus() {
  inputRef.value?.focus()
}

defineExpose({ focus })
</script>

<template>
  <div class="device-search-collapse" :class="{ 'is-open': open }" :aria-hidden="!open">
    <div class="device-search-collapse-inner" :inert="!open">
      <div class="device-search-bar">
        <div class="device-search-field">
          <Search class="device-search-icon" aria-hidden="true" />
          <input
            ref="inputRef"
            :value="query"
            :tabindex="open ? 0 : -1"
            type="text"
            class="device-search-input"
            :placeholder="t('deviceSearchPlaceholder')"
            :aria-label="t('deviceSearchPlaceholder')"
            autocomplete="off"
            spellcheck="false"
            @input="onInput"
            @keydown.enter.prevent="emit('submit')"
            @keydown.escape.prevent="emit('close')"
          />
          <button
            v-if="query"
            type="button"
            :tabindex="open ? 0 : -1"
            class="device-search-clear"
            :aria-label="t('clearInput')"
            @click="clearQuery"
          >
            <X />
          </button>
        </div>

        <SmoothSwitch
          :model-value="mode"
          :options="modeOptions"
          :label="t('navDevices')"
          @update:model-value="onModeChange"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.device-search-collapse {
  display: grid;
  grid-template-rows: 0fr;
  opacity: 0;
  margin-bottom: 0;
  pointer-events: none;
  transition:
    grid-template-rows 200ms cubic-bezier(0.22, 1, 0.36, 1),
    opacity 150ms ease,
    margin-bottom 200ms cubic-bezier(0.22, 1, 0.36, 1);
}

.device-search-collapse.is-open {
  grid-template-rows: 1fr;
  opacity: 1;
  margin-bottom: 10px;
  pointer-events: auto;
}

.device-search-collapse-inner {
  overflow: hidden;
  min-height: 0;
}

.device-search-bar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 4px 2px 6px;
}

.device-search-field {
  flex: 1 1 200px;
  min-width: 0;
  height: 34px;
  padding: 0 8px 0 11px;
  border-radius: 999px;
  background: var(--win-input, var(--surface-subtle));
  border: 1px solid var(--win-line, transparent);
  display: flex;
  align-items: center;
  gap: 7px;
  transition: background 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease;
}

.device-search-field:focus-within {
  background: var(--win-input-focus, var(--surface-elevated));
  border-color: var(--win-line-strong, var(--line-strong));
  box-shadow: var(--win-focus-shadow, none);
}

.device-search-icon {
  width: 14px;
  height: 14px;
  color: var(--win-ink-3, var(--muted));
  flex-shrink: 0;
}

.device-search-input {
  flex: 1;
  min-width: 0;
  border: none;
  background: transparent;
  color: var(--win-ink, var(--ink));
  font-size: 13px;
  outline: none;
}

.device-search-input::placeholder {
  color: var(--win-ink-3, var(--muted));
}

.device-search-clear {
  width: 20px;
  height: 20px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--win-ink-3, var(--muted));
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 0.14s ease, color 0.14s ease;
}

.device-search-clear svg {
  width: 12px;
  height: 12px;
}

.device-search-clear:hover {
  background: var(--win-soft-hover, var(--surface-hover));
  color: var(--win-ink, var(--ink));
}

@media (max-width: 759px) {
  .device-search-field {
    height: 38px;
  }

  .device-search-input {
    font-size: 16px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .device-search-collapse {
    transition: none;
  }
}
</style>
