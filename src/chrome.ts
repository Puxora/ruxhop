import { inject, provide, ref, type InjectionKey, type Ref } from 'vue'

export interface SubpageChrome {
  title?: string
  backLabel?: string
  hideSettings?: boolean
  divider?: boolean
  onBack: () => void
}

export interface ChromeContext {
  subpage: Ref<SubpageChrome | null>
  hasUpdate: Ref<boolean>
  setSubpage: (next: SubpageChrome | null) => void
  setHasUpdate: (next: boolean) => void
}

const ChromeKey: InjectionKey<ChromeContext> = Symbol('relayleaf-chrome')

export function provideChrome(): ChromeContext {
  const subpage = ref<SubpageChrome | null>(null)
  const hasUpdate = ref(false)
  const ctx: ChromeContext = {
    subpage,
    hasUpdate,
    setSubpage(next) {
      subpage.value = next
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
      hasUpdate: ref(false),
      setSubpage: () => {},
      setHasUpdate: () => {},
    }
  )
}
