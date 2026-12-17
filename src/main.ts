import { createApp } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import App from './App.vue'
import { i18n } from './i18n'
import './style.css'
if (isTauri()) {
  document.documentElement.classList.add('desktop-window')
  document.documentElement.classList.toggle('mac-window', /Macintosh/i.test(navigator.userAgent))
} else if (typeof window !== 'undefined' && window.visualViewport) {
  const vv = window.visualViewport
  const syncViewport = () => {
    if (window.innerWidth < 760) {
      const keyboardOpen = window.innerHeight - vv.height > 120
      if (keyboardOpen) {
        document.documentElement.style.setProperty('--app-height', `${Math.round(vv.height)}px`)
      } else {
        document.documentElement.style.removeProperty('--app-height')
      }
      if (window.scrollY !== 0 || window.scrollX !== 0) {
        window.scrollTo(0, 0)
      }
    } else {
      document.documentElement.style.removeProperty('--app-height')
    }
  }
  syncViewport()
  vv.addEventListener('resize', syncViewport)
  vv.addEventListener('scroll', syncViewport)
  window.addEventListener('orientationchange', syncViewport)
}
createApp(App).use(i18n).mount('#app')
if (import.meta.env.PROD && !isTauri() && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' }).catch(() => {})
}
