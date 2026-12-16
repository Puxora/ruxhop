<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ChevronLeft, Minus, Plus, RefreshCw, Settings2, X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { startWindowDrag, type SubpageChrome, type TitlebarAction } from '../chrome'

const props = defineProps<{
  settingsOpen?: boolean
  subpage?: SubpageChrome | null
  actions?: TitlebarAction[]
  hasUpdate?: boolean
}>()

const emit = defineEmits<{
  toggleSettings: []
  back: []
}>()

const { t } = useI18n()
const desktop = isTauri()
const nativeControls = document.documentElement.classList.contains('mac-window')

const showSettingsBtn = computed(() => !props.subpage?.hideSettings)
const actionIcons = {
  refresh: RefreshCw,
  add: Plus,
} as const

// A hidden WebView can retain :hover without a corresponding pointerleave.
const pointerOnControls = ref(false)

function resetControlHover() {
  pointerOnControls.value = false
}

onMounted(() => {
  if (!desktop) return
  window.addEventListener('blur', resetControlHover)
  document.addEventListener('visibilitychange', resetControlHover)
})

onBeforeUnmount(() => {
  window.removeEventListener('blur', resetControlHover)
  document.removeEventListener('visibilitychange', resetControlHover)
})

async function handleWindowAction(event: MouseEvent, action: 'minimize' | 'close') {
  if (!desktop) return
  resetControlHover()
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.blur()
  await getCurrentWindow()[action]()
}
</script>

<template>
  <header
    class="titlebar window-drag-region"
    :class="{ 'is-desktop': desktop, 'has-divider': Boolean(subpage?.divider) }"
    @mousedown="startWindowDrag"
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

    <div v-else class="brand-zone">
      <img src="/ruxhop.png" alt="" class="brand-logo" draggable="false" />
      <span class="brand-name">{{ t('title') }}</span>
    </div>

    <div class="drag-spacer" />

    <div class="titlebar-actions">
      <AppTooltip
        v-for="action in actions || []"
        :key="action.key"
        :content="action.label"
        placement="bottom"
      >
        <button
          type="button"
          class="icon-btn"
          :class="{ 'is-soft': action.soft }"
          :aria-label="action.label"
          @click="action.onClick"
        >
          <component :is="actionIcons[action.icon]" />
        </button>
      </AppTooltip>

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

      <div
        v-if="desktop && !nativeControls"
        class="win-controls"
        :class="{ 'has-pointer': pointerOnControls }"
        @pointermove="pointerOnControls = true"
        @pointerleave="resetControlHover"
        @pointercancel="resetControlHover"
      >
        <span v-if="showSettingsBtn || (actions && actions.length)" class="win-gap" aria-hidden="true" />
        <AppTooltip :content="t('minimize')" placement="bottom">
          <button
            type="button"
            class="win-btn"
            :aria-label="t('minimize')"
            @click="handleWindowAction($event, 'minimize')"
          >
            <Minus />
          </button>
        </AppTooltip>
        <AppTooltip :content="t('close')" placement="bottom">
          <button
            type="button"
            class="win-btn is-close"
            :aria-label="t('close')"
            @click="handleWindowAction($event, 'close')"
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
