import { createI18n } from 'vue-i18n'
import zhCN from './zh-CN/messages.json'
import enUS from './en-US/messages.json'

export type SiteLocale = 'zh-CN' | 'en-US'

const STORAGE_KEY = 'ruxhop-site-locale'

function detectInitialLocale(): SiteLocale {
  if (typeof window === 'undefined') return 'zh-CN'
  const saved = window.localStorage.getItem(STORAGE_KEY)
  if (saved === 'zh-CN' || saved === 'en-US') return saved
  const lang = (window.navigator.language || '').toLowerCase()
  return lang.startsWith('zh') ? 'zh-CN' : 'en-US'
}

export const i18n = createI18n({
  legacy: false,
  locale: detectInitialLocale(),
  fallbackLocale: 'zh-CN',
  messages: {
    'zh-CN': zhCN,
    'en-US': enUS,
  },
})

export function setSiteLocale(next: SiteLocale) {
  i18n.global.locale.value = next
  if (typeof window !== 'undefined') {
    window.localStorage.setItem(STORAGE_KEY, next)
    document.documentElement.lang = next
  }
}

export function toggleSiteLocale() {
  const next: SiteLocale = i18n.global.locale.value === 'zh-CN' ? 'en-US' : 'zh-CN'
  setSiteLocale(next)
}
