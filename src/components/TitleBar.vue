<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Minus, Settings2, X } from 'lucide-vue-next'

defineProps<{
  settingsOpen?: boolean
}>()

const emit = defineEmits<{
  toggleSettings: []
}>()

const { t } = useI18n()
const desktop = isTauri()

async function startDrag(event: MouseEvent) {
  if (!desktop || event.button !== 0) return
  try {
    await getCurrentWindow().startDragging()
  } catch {
    // Ignore when dragging is not permitted
  }
}

async function minimizeWindow() {
  if (!desktop) return
  await getCurrentWindow().minimize()
}

async function closeWindow() {
  if (!desktop) return
  await getCurrentWindow().close()
}
</script>

<template>
  <header class="titlebar" :class="{ 'is-desktop': desktop }" @mousedown.self="startDrag">
    <div
      class="brand-zone"
      :data-tauri-drag-region="desktop ? '' : undefined"
      @mousedown="startDrag"
    >
      <img src="/relayleaf.svg" alt="" class="brand-logo" draggable="false" />
      <span class="brand-name">{{ t('title') }}</span>
    </div>

    <div
      class="drag-spacer"
      :data-tauri-drag-region="desktop ? '' : undefined"
      @mousedown="startDrag"
    />

    <div class="titlebar-actions">
      <button
        type="button"
        class="icon-btn titlebar-settings"
        :class="{ 'is-active': settingsOpen }"
        :aria-pressed="settingsOpen"
        :title="t('settings')"
        @click="emit('toggleSettings')"
      >
        <Settings2 />
      </button>

      <template v-if="desktop">
        <span class="win-gap" aria-hidden="true" />
        <button type="button" class="win-btn" :title="t('minimize')" @click="minimizeWindow">
          <Minus />
        </button>
        <button type="button" class="win-btn is-close" :title="t('close')" @click="closeWindow">
          <X />
        </button>
      </template>
    </div>
  </header>
</template>
