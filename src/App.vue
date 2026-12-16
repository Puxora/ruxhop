<script setup lang="ts">
import { defineAsyncComponent, onBeforeUnmount, onMounted, ref, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import TitleBar from './components/TitleBar.vue'
import { isMacDesktop, provideChrome } from './chrome'
import { useTheme } from './theme'
import { preferences } from './preferences'

const { t, locale } = useI18n()
useTheme()
const chrome = provideChrome()

const desktop = isTauri()
const query = new URLSearchParams(location.search)
const portal = !desktop && query.has('pool')
  ? defineAsyncComponent(() => import('./pool/PoolAdmin.vue'))
  : !desktop && query.has('login') && !['web', 'link'].includes(query.get('login') || '')
    ? defineAsyncComponent(() => import('./pool/LoginPortal.vue'))
    : null
const macDesktop = desktop && isMacDesktop()
const settingsOpen = ref(false)
const surface = desktop
  ? defineAsyncComponent(() => import('./Desktop.vue'))
  : defineAsyncComponent(() => import('./Guest.vue'))

watchEffect(() => {
  document.documentElement.lang = locale.value
  localStorage.setItem(preferences.language, locale.value)
  document.title = t('title')
})

function handleBack() {
  chrome.subpage.value?.onBack()
}

let offOpenSettings: UnlistenFn | undefined

onMounted(async () => {
  if (!desktop) return
  offOpenSettings = await listen('open-settings', () => {
    settingsOpen.value = true
    void invoke('device', { args: { op: 'takeOpenSettings' } }).catch(() => {})
  })
  const pending = await invoke<{ open?: boolean }>('device', {
    args: { op: 'takeOpenSettings' },
  }).catch(() => ({ open: false }))
  if (pending?.open) {
    settingsOpen.value = true
  }
})

onBeforeUnmount(() => {
  offOpenSettings?.()
})
</script>

<template>
  <component :is="portal" v-if="portal" />
  <main v-else class="shell" :class="desktop ? 'desktop-shell' : 'web-shell'">
    <TitleBar
      v-if="!macDesktop"
      :settings-open="settingsOpen"
      :subpage="chrome.subpage.value"
      :actions="chrome.actions.value"
      :has-update="chrome.hasUpdate.value"
      @back="handleBack"
      @toggle-settings="settingsOpen = !settingsOpen"
    />
    <div class="shell-stage">
      <component :is="surface" v-model:settings-open="settingsOpen" />
    </div>
  </main>
</template>
