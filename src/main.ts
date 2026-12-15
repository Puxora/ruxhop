import { createApp } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import App from './App.vue'
import { i18n } from './i18n'
import './style.css'
if (isTauri()) {
  document.documentElement.classList.add('desktop-window')
}
createApp(App).use(i18n).mount('#app')
if (import.meta.env.PROD && !isTauri() && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' }).catch(() => {})
}
