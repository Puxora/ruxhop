import { computed, ref } from 'vue'

export type ThemeMode = 'system' | 'light' | 'dark'

const STORAGE_KEY = 'ruxhop-site-theme'

function readSaved(): ThemeMode {
  if (typeof window === 'undefined') return 'system'
  const value = window.localStorage.getItem(STORAGE_KEY)
  if (value === 'light' || value === 'dark' || value === 'system') return value
  return 'system'
}

const media =
  typeof window !== 'undefined' && 'matchMedia' in window
    ? window.matchMedia('(prefers-color-scheme: dark)')
    : undefined

const mode = ref<ThemeMode>(readSaved())
const systemDark = ref(media?.matches ?? false)
const isDark = computed(() => (mode.value === 'system' ? systemDark.value : mode.value === 'dark'))

function applyTheme() {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.classList.toggle('dark', isDark.value)
  root.dataset.theme = isDark.value ? 'dark' : 'light'
  root.style.colorScheme = isDark.value ? 'dark' : 'light'
}

media?.addEventListener('change', (event) => {
  systemDark.value = event.matches
  applyTheme()
})

applyTheme()

export function useTheme() {
  function setTheme(next: ThemeMode) {
    mode.value = next
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(STORAGE_KEY, next)
    }
    applyTheme()
  }

  function cycleTheme() {
    const next: ThemeMode = isDark.value ? 'light' : 'dark'
    setTheme(next)
  }

  return { mode, isDark, setTheme, cycleTheme }
}
