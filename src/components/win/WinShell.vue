<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { isTauri } from '@tauri-apps/api/core'
import {
  Clipboard,
  History,
  Home,
  Minus,
  Monitor,
  Settings,
  UserRound,
  X,
} from 'lucide-vue-next'
import type { Provider } from '../../account'
import { startWindowDrag } from '../../chrome'
import ProviderIcon from '../ProviderIcon.vue'

export type WinNavKey =
  | 'home'
  | 'devices'
  | 'clipboard'
  | 'history'
  | 'settings'
  | 'login'

const props = defineProps<{
  active: WinNavKey
  mac?: boolean
  hideWindowControls?: boolean
  clipboardBadge?: number
  historyBadge?: number
  hasUpdate?: boolean
  accountLabel?: string
  accountProvider?: Provider
  toast?: string
  updateToast?: string
  miniTransfer?: { label: string; percent: number }
}>()

const emit = defineEmits<{
  select: [key: WinNavKey]
  openMiniTransfer: []
  openUpdateToast: []
}>()

const { t } = useI18n()
const desktop = isTauri()

const primaryItems = computed(() => [
  { key: 'home' as const, label: t('navHome'), icon: Home },
  { key: 'devices' as const, label: t('navDevices'), icon: Monitor },
  {
    key: 'clipboard' as const,
    label: t('navClipboard'),
    icon: Clipboard,
    badge: props.clipboardBadge || undefined,
  },
  {
    key: 'history' as const,
    label: t('navHistory'),
    icon: History,
    badge: props.historyBadge || undefined,
  },
])

const primaryIndex = computed(() => primaryItems.value.findIndex((i) => i.key === props.active))

const primarySliderStyle = computed(() => {
  if (primaryIndex.value < 0) return { opacity: '0', transform: 'translateY(0px)' }
  return {
    opacity: '1',
    transform: `translateY(${primaryIndex.value * 38}px)`,
  }
})

const bottomSliderStyle = computed(() => {
  if (props.active === 'settings') {
    return { opacity: '1', transform: 'translateY(0px)' }
  }
  if (props.active === 'login') {
    return { opacity: '1', transform: 'translateY(49px)' }
  }
  return { opacity: '0', transform: 'translateY(0px)' }
})

async function handleWindowAction(action: 'minimize' | 'close') {
  if (!desktop) return
  await getCurrentWindow()[action]()
}
</script>

<template>
  <div class="win-shell" :class="{ 'is-mac': mac }">
    <!-- Left Sidebar -->
    <aside class="win-sidebar">
      <div>
        <div class="win-brand window-drag-region" @mousedown="startWindowDrag">
          <img src="/ruxhop.png" alt="" class="win-brand-icon" draggable="false" />
          <span class="win-brand-name">{{ t('title') }}</span>
        </div>

        <nav class="win-nav-group win-nav-primary" :aria-label="t('title')">
          <div class="win-nav-slider" :style="primarySliderStyle" aria-hidden="true" />
          <button
            v-for="item in primaryItems"
            :key="item.key"
            type="button"
            class="win-nav-btn"
            :class="{ 'is-active': active === item.key }"
            @click="emit('select', item.key)"
          >
            <span class="win-nav-lead">
              <component :is="item.icon" />
              <span class="win-nav-text">{{ item.label }}</span>
            </span>
            <span v-if="item.badge" class="win-nav-badge">{{ item.badge }}</span>
          </button>
        </nav>
      </div>

      <!-- Bottom Dock -->
      <div class="win-nav-group">
        <div class="win-nav-slider" :style="bottomSliderStyle" aria-hidden="true" />

        <button
          type="button"
          class="win-nav-btn"
          :class="{ 'is-active': active === 'settings' }"
          @click="emit('select', 'settings')"
        >
          <span class="win-nav-lead">
            <Settings />
            <span class="win-nav-text">{{ t('navSettings') }}</span>
          </span>
          <span v-if="hasUpdate && active !== 'settings'" class="win-update-dot" aria-hidden="true" />
        </button>

        <div class="win-nav-divider" aria-hidden="true" />

        <button
          type="button"
          class="win-nav-btn"
          :class="{ 'is-active': active === 'login' }"
          @click="emit('select', accountLabel ? 'settings' : 'login')"
        >
          <span class="win-nav-lead">
            <ProviderIcon v-if="accountLabel && accountProvider" :provider="accountProvider" :size="16" />
            <UserRound v-else />
            <span class="win-nav-text">{{ accountLabel || t('navSignIn') }}</span>
          </span>
        </button>
      </div>
    </aside>

    <!-- Right Luminous Canvas -->
    <section class="win-canvas">
      <header
        class="win-top-drag window-drag-region"
        :class="{ 'is-minimal': mac || hideWindowControls }"
        @mousedown="startWindowDrag"
      >
        <template v-if="!mac && !hideWindowControls">
          <button
            type="button"
            class="win-ctrl-btn"
            :aria-label="t('minimize')"
            @click="handleWindowAction('minimize')"
          >
            <Minus />
          </button>
          <button
            type="button"
            class="win-ctrl-btn is-close"
            :aria-label="t('close')"
            @click="handleWindowAction('close')"
          >
            <X />
          </button>
        </template>
      </header>

      <div class="win-body">
        <slot />
      </div>

      <button
        v-if="miniTransfer"
        type="button"
        class="win-mini-job"
        @click="emit('openMiniTransfer')"
      >
        <span>{{ miniTransfer.label }}</span>
        <span>{{ miniTransfer.percent }}%</span>
      </button>

      <div v-if="toast" class="win-toast" role="status">{{ toast }}</div>
      <button
        v-else-if="updateToast"
        type="button"
        class="win-toast is-update"
        role="status"
        @click="emit('openUpdateToast')"
      >
        <span class="win-toast-dot" aria-hidden="true" />
        <span>{{ t('updateNoticeToast', { v: updateToast }) }}</span>
        <span class="win-toast-action">{{ t('updateNoticeAction') }}</span>
      </button>
    </section>
  </div>
</template>
