import { onBeforeUnmount, onMounted, watch, type Ref } from 'vue'

export function useAutoRefresh(
  enabled: () => boolean,
  trigger: () => void,
  watchSource: Ref<unknown>,
  cooldownMs = 3000,
) {
  let lastRun = 0

  function run() {
    if (!enabled()) return
    const now = Date.now()
    if (now - lastRun < cooldownMs) return
    lastRun = now
    trigger()
  }

  function onFocus() {
    run()
  }

  function onVisibility() {
    if (!document.hidden) run()
  }

  onMounted(() => {
    window.addEventListener('online', onFocus)
    window.addEventListener('pageshow', onFocus)
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onVisibility)
  })

  onBeforeUnmount(() => {
    window.removeEventListener('online', onFocus)
    window.removeEventListener('pageshow', onFocus)
    window.removeEventListener('focus', onFocus)
    document.removeEventListener('visibilitychange', onVisibility)
  })

  watch(watchSource, () => {
    run()
  })
}
