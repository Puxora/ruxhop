<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ChevronLeft, Minus, Settings2, X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import type { SubpageChrome } from '../chrome'

const props = defineProps<{
  settingsOpen?: boolean
  subpage?: SubpageChrome | null
  hasUpdate?: boolean
}>()

const emit = defineEmits<{
  toggleSettings: []
  back: []
}>()

const { t } = useI18n()
const desktop = isTauri()

const showSettingsBtn = computed(() => !props.subpage?.hideSettings)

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
  <header
    class="titlebar"
    :class="{ 'is-desktop': desktop, 'has-divider': Boolean(subpage?.divider) }"
    @mousedown.self="startDrag"
  >
    <div v-if="subpage" class="titlebar-back-zone">
      <AppTooltip :content="t('back')" placement="bottom">
        <button
          type="button"
          class="titlebar-back-btn"
          :aria-label="t('back')"
          @click="emit('back')"
        >
          <ChevronLeft />
          <span v-if="subpage.backLabel">{{ subpage.backLabel }}</span>
        </button>
      </AppTooltip>
      <span v-if="subpage.title" class="titlebar-sub-title">{{ subpage.title }}</span>
    </div>

    <div
      v-else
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
      <AppTooltip v-if="showSettingsBtn" :content="t('settings')" placement="bottom">
        <button
          type="button"
          class="icon-btn titlebar-settings"
          :class="{ 'is-active': settingsOpen }"
          :aria-pressed="settingsOpen"
          :aria-label="t('settings')"
          @click="emit('toggleSettings')"
        >
          <Settings2 />
          <span v-if="hasUpdate && !settingsOpen" class="settings-update-dot" aria-hidden="true" />
        </button>
      </AppTooltip>

      <div v-if="desktop" class="win-controls">
        <span v-if="showSettingsBtn" class="win-gap" aria-hidden="true" />
        <AppTooltip :content="t('minimize')" placement="bottom">
          <button
            type="button"
            class="win-btn"
            :aria-label="t('minimize')"
            @click="minimizeWindow"
          >
            <Minus />
          </button>
        </AppTooltip>
        <AppTooltip :content="t('close')" placement="bottom">
          <button
            type="button"
            class="win-btn is-close"
            :aria-label="t('close')"
            @click="closeWindow"
          >
            <X />
          </button>
        </AppTooltip>
      </div>
    </div>
  </header>
</template>

<style scoped>
.win-controls {
  display: inline-flex;
  align-items: center;
  height: 100%;
}

.win-controls :deep(.tooltip-trigger) {
  height: 100%;
}

.titlebar-settings {
  position: relative;
}

.settings-update-dot {
  position: absolute;
  top: 5px;
  right: 5px;
  width: 6.5px;
  height: 6.5px;
  border-radius: 50%;
  background: var(--brand);
  box-shadow: 0 0 0 1.5px var(--titlebar-bg);
}
</style>
