<script setup lang="ts">
import { defineAsyncComponent, ref, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { isTauri } from '@tauri-apps/api/core'
import TitleBar from './components/TitleBar.vue'
import { useTheme } from './theme'

const { t, locale } = useI18n()
useTheme()

const desktop = isTauri()
const settingsOpen = ref(false)
const surface = desktop
  ? defineAsyncComponent(() => import('./Desktop.vue'))
  : defineAsyncComponent(() => import('./Guest.vue'))

watchEffect(() => {
  document.documentElement.lang = locale.value
  localStorage.setItem('language', locale.value)
  document.title = t('title')
})
</script>

<template>
  <main class="shell" :class="desktop ? 'desktop-shell' : 'web-shell'">
    <TitleBar :settings-open="settingsOpen" @toggle-settings="settingsOpen = !settingsOpen" />
    <div class="shell-stage">
      <component :is="surface" v-model:settings-open="settingsOpen" />
    </div>
  </main>
</template>
