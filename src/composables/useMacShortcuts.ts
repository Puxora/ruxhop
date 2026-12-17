import { onBeforeUnmount, onMounted, type Ref } from 'vue'

export interface MacShortcutHandlers {
  enabled: Ref<boolean>
  blocked: Ref<boolean>
  canBack: Ref<boolean>
  settingsOpen: Ref<boolean>
  onTab: (key: 'home' | 'devices' | 'clipboard' | 'history') => void
  onSettings: () => void
  onRefresh: () => void
  onBack: () => void
  onCloseSettings: () => void
}

export function useMacShortcuts(mac: boolean, handlers: MacShortcutHandlers) {
  function onKeydown(event: KeyboardEvent) {
    if (!handlers.enabled.value || handlers.blocked.value) return
    if (document.querySelector('dialog[open]')) return
    const target = event.target as HTMLElement | null
    const typing = Boolean(target?.closest('input, textarea, select, [contenteditable="true"]'))

    if (event.metaKey && !event.ctrlKey && !event.altKey) {
      if (event.key === ',') {
        event.preventDefault()
        handlers.onSettings()
      } else if (!typing && event.key === '1') {
        event.preventDefault()
        handlers.onTab('home')
      } else if (!typing && event.key === '2') {
        event.preventDefault()
        handlers.onTab('devices')
      } else if (!typing && event.key === '3') {
        event.preventDefault()
        handlers.onTab('clipboard')
      } else if (!typing && event.key === '4') {
        event.preventDefault()
        handlers.onTab('history')
      } else if (!typing && event.key.toLowerCase() === 'r') {
        event.preventDefault()
        handlers.onRefresh()
      }
      return
    }

    if (event.key === 'Escape' && !typing) {
      if (handlers.canBack.value) {
        event.preventDefault()
        handlers.onBack()
      } else if (handlers.settingsOpen.value) {
        event.preventDefault()
        handlers.onCloseSettings()
      }
    }
  }

  onMounted(() => {
    if (mac) window.addEventListener('keydown', onKeydown)
  })

  onBeforeUnmount(() => {
    if (mac) window.removeEventListener('keydown', onKeydown)
  })
}
