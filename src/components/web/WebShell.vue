<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Clipboard,
  History,
  Home,
  Monitor,
  Settings,
  UserRound,
} from 'lucide-vue-next'
import type { Provider } from '../../account'
import type { WinNavKey } from '../win/WinShell.vue'
import ProviderIcon from '../ProviderIcon.vue'

const props = defineProps<{
  active: WinNavKey
  clipboardBadge?: number
  historyBadge?: number
  accountLabel?: string
  accountProvider?: Provider
  toast?: string
  miniTransfer?: { label: string; percent: number }
}>()

const emit = defineEmits<{
  select: [key: WinNavKey]
  openMiniTransfer: []
  dismissToast: []
}>()

const { t } = useI18n()

const primaryItems = computed(() => [
  { key: 'home' as const, label: t('navHome'), shortLabel: t('navHome'), icon: Home },
  { key: 'devices' as const, label: t('navDevices'), shortLabel: t('tabDevices'), icon: Monitor },
  {
    key: 'clipboard' as const,
    label: t('navClipboard'),
    shortLabel: t('tabClipboard'),
    icon: Clipboard,
    badge: props.clipboardBadge || undefined,
  },
  {
    key: 'history' as const,
    label: t('navHistory'),
    shortLabel: t('tabHistory'),
    icon: History,
    badge: props.historyBadge || undefined,
  },
])

const mobileTabs = computed(() => [
  ...primaryItems.value,
  {
    key: 'settings' as const,
    label: t('navSettings'),
    shortLabel: t('navSettings'),
    icon: Settings,
    badge: undefined,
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
    return { opacity: '1', transform: 'translateY(45px)' }
  }
  return { opacity: '0', transform: 'translateY(0px)' }
})
</script>

<template>
  <div class="web-app-shell">
    <!-- Desktop Left Sidebar (>= 760px) -->
    <aside class="win-sidebar">
      <div>
        <div class="win-brand">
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

    <!-- Mobile Top Header (< 760px) -->
    <header class="web-mobile-header">
      <div class="web-mobile-brand">
        <img src="/ruxhop.png" alt="" draggable="false" />
        <span>{{ t('title') }}</span>
      </div>

      <button
        type="button"
        class="web-mobile-account"
        :class="{ 'is-active': active === 'login' }"
        @click="emit('select', accountLabel ? 'settings' : 'login')"
      >
        <ProviderIcon v-if="accountLabel && accountProvider" :provider="accountProvider" :size="14" />
        <UserRound v-else />
        <span>{{ accountLabel || t('navSignIn') }}</span>
      </button>
    </header>

    <!-- Right / Main Luminous Canvas -->
    <section class="win-canvas">
      <div class="win-top-drag" aria-hidden="true" />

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

      <button
        v-if="toast"
        type="button"
        class="win-toast"
        role="status"
        @click="emit('dismissToast')"
      >
        {{ toast }}
      </button>
    </section>

    <!-- Mobile Frosted Bottom TabBar (< 760px) -->
    <nav class="web-mobile-tabbar" :aria-label="t('title')">
      <button
        v-for="tab in mobileTabs"
        :key="tab.key"
        type="button"
        class="web-tab-btn"
        :class="{ 'is-active': active === tab.key }"
        @click="emit('select', tab.key)"
      >
        <span class="web-tab-icon">
          <component :is="tab.icon" />
          <span v-if="tab.badge" class="web-tab-badge">{{ tab.badge }}</span>
        </span>
        <span class="web-tab-label">{{ tab.shortLabel }}</span>
      </button>
    </nav>
  </div>
</template>
