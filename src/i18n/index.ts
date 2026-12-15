import { createI18n } from 'vue-i18n'
import { preferences } from '../preferences'
import zh from './zh-CN/messages.json'
import en from './en-US/messages.json'
import zhTray from './zh-CN/tray.json'
import enTray from './en-US/tray.json'
export const i18n = createI18n({
  legacy: false,
  locale: localStorage.getItem(preferences.language) || 'zh-CN',
  fallbackLocale: 'zh-CN',
  messages: { 'zh-CN': { ...zh, tray: zhTray }, 'en-US': { ...en, tray: enTray } },
})
export function size(bytes: number) {
  const i = Math.min(3, Math.floor(Math.log2(Math.max(bytes, 1)) / 10))
  return (bytes / 1024 ** i).toFixed(i ? 1 : 0) + ' ' + i18n.global.t('units.' + i)
}
