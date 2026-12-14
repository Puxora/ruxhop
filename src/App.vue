<script setup lang="ts">
import { defineAsyncComponent, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { isTauri } from '@tauri-apps/api/core'
import { Languages } from 'lucide-vue-next'
const { t, locale } = useI18n()
const surface = isTauri()
  ? defineAsyncComponent(() => import('./Desktop.vue'))
  : defineAsyncComponent(() => import('./Guest.vue'))
watchEffect(() => {
  document.documentElement.lang = locale.value
  localStorage.setItem('language', locale.value)
  document.title = t('title')
})
</script>
<template>
  <main class="shell">
    <header class="flex items-center justify-between">
      <div class="wordmark flex items-center"><img src="/relayleaf.svg" alt="" />{{ t('title') }}</div>
      <button class="icon" :title="t('other')" @click="locale = locale === 'zh-CN' ? 'en-US' : 'zh-CN'">
        <Languages />
      </button>
    </header>
    <component :is="surface" />
  </main>
</template>
