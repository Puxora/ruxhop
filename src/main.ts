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
  const root = document.documentElement
  const syncViewport = () => {
    const mobileLayout = window.innerWidth < 760
    const unzoomedHeight = vv.height * vv.scale
    const keyboardOpen = mobileLayout && window.innerHeight - unzoomedHeight > 120
    root.classList.toggle('web-keyboard-open', keyboardOpen)
    if (keyboardOpen) {
      root.style.setProperty('--app-height', `${Math.round(vv.height)}px`)
    } else {
      root.style.removeProperty('--app-height')
    }
    if (mobileLayout && (window.scrollY !== 0 || window.scrollX !== 0)) {
      window.scrollTo(0, 0)
    }
  }
  syncViewport()
  vv.addEventListener('resize', syncViewport)
  vv.addEventListener('scroll', syncViewport)
  window.addEventListener('resize', syncViewport)
  window.addEventListener('orientationchange', syncViewport)
  window.addEventListener('pageshow', syncViewport)
  window.addEventListener('focusout', () => {
    window.setTimeout(syncViewport, 80)
  })
}
createApp(App).use(i18n).mount('#app')
if (import.meta.env.PROD && !isTauri() && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' }).catch(() => {})
}
