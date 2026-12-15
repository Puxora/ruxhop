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

function applyTheme() {
  if (typeof document === 'undefined') return
  document.documentElement.classList.toggle('dark', isDark.value)
  document.documentElement.dataset.theme = isDark.value ? 'dark' : 'light'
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
