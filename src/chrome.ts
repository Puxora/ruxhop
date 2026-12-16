import { inject, provide, ref, type InjectionKey, type Ref } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

export function isMacDesktop(): boolean {
  return (
    typeof document !== 'undefined' &&
    document.documentElement.classList.contains('mac-window')
  )
}

// Native drag regions consume the press before it reaches the DOM on WebView2.
// Other desktop webviews still deliver mousedown and need the Tauri fallback.
export function startWindowDrag(event: MouseEvent) {
  if (!isTauri() || event.defaultPrevented || event.button !== 0 || event.detail > 1) return
  const target = event.target
  if (!(target instanceof Element)) return
  if (target.closest('button, a, input, textarea, select, [role="button"]')) return
  event.preventDefault()
  void getCurrentWindow().startDragging().catch((error) => console.warn('startDragging', error))
}

export interface TitlebarAction {
  key: string
  label: string
  icon: 'refresh' | 'add'
  soft?: boolean
  onClick: () => void
}

export interface SubpageChrome {
  title?: string
  backLabel?: string
  hideSettings?: boolean
  divider?: boolean
  onBack: () => void
}

export interface ChromeContext {
  subpage: Ref<SubpageChrome | null>
  actions: Ref<TitlebarAction[]>
  hasUpdate: Ref<boolean>
  setSubpage: (next: SubpageChrome | null) => void
  setActions: (next: TitlebarAction[]) => void
  setHasUpdate: (next: boolean) => void
}

const ChromeKey: InjectionKey<ChromeContext> = Symbol('ruxhop-chrome')

export function provideChrome(): ChromeContext {
  const subpage = ref<SubpageChrome | null>(null)
  const actions = ref<TitlebarAction[]>([])
  const hasUpdate = ref(false)
  const ctx: ChromeContext = {
    subpage,
    actions,
    hasUpdate,
    setSubpage(next) {
      subpage.value = next
    },
    setActions(next) {
      actions.value = next
    },
    setHasUpdate(next) {
      hasUpdate.value = next
    },
  }
  provide(ChromeKey, ctx)
  return ctx
}

export function useChrome(): ChromeContext {
  return (
    inject(ChromeKey) ?? {
      subpage: ref<SubpageChrome | null>(null),
      actions: ref<TitlebarAction[]>([]),
      hasUpdate: ref(false),
      setSubpage: () => {},
      setActions: () => {},
      setHasUpdate: () => {},
    }
  )
}
