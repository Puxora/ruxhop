import { computed, ref } from 'vue'
import { preferences } from './preferences'

export type ThemeMode = 'system' | 'light' | 'dark'

const STORAGE_KEY = preferences.theme

function readSavedMode(): ThemeMode {
  const saved = localStorage.getItem(STORAGE_KEY)
  if (saved === 'light' || saved === 'dark' || saved === 'system') return saved
  return 'system'
}

const media =
  typeof window !== 'undefined' && 'matchMedia' in window
    ? window.matchMedia('(prefers-color-scheme: dark)')
    : undefined

const mode = ref<ThemeMode>(readSavedMode())
const systemDark = ref(media?.matches ?? false)

const isDark = computed(() => (mode.value === 'system' ? systemDark.value : mode.value === 'dark'))

function readBootThemeColors(): { light: string; dark: string } {
  if (typeof document === 'undefined') return { light: '', dark: '' }
  const metas = Array.from(document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]'))
  const light = metas.find((m) => m.media.includes('light'))?.content || ''
  const dark = metas.find((m) => m.media.includes('dark'))?.content || ''
  return { light, dark }
}

const bootThemeColors = readBootThemeColors()

function syncThemeColor() {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  const computedColor = getComputedStyle(root).getPropertyValue('--titlebar-bg').trim()
  const color = computedColor || (isDark.value ? bootThemeColors.dark : bootThemeColors.light)
  if (!color) return

  const metas = Array.from(document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]'))
  let active = metas.find((m) => !m.media)
  for (const m of metas) {
    if (m !== active) m.remove()
  }
  if (!active) {
    active = document.createElement('meta')
    active.name = 'theme-color'
    document.head.appendChild(active)
  }
  if (active.content !== color) {
    active.content = color
  }
}

function applyTheme() {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.classList.toggle('dark', isDark.value)
  root.dataset.theme = isDark.value ? 'dark' : 'light'
  root.style.colorScheme = isDark.value ? 'dark' : 'light'
  syncThemeColor()
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(syncThemeColor)
  }
}

media?.addEventListener('change', (event) => {
  systemDark.value = event.matches
  applyTheme()
})

applyTheme()

export function useTheme() {
  function setTheme(next: ThemeMode) {
    mode.value = next
    localStorage.setItem(STORAGE_KEY, next)
    applyTheme()
  }

  function cycleTheme() {
    const order: ThemeMode[] = ['system', 'light', 'dark']
    const next = order[(order.indexOf(mode.value) + 1) % order.length]
    setTheme(next)
  }

  return {
    mode,
    isDark,
    setTheme,
    cycleTheme,
  }
}
