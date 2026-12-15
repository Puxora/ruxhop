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
  setSubpage: (next: SubpageChrome | null) => void
}

const ChromeKey: InjectionKey<ChromeContext> = Symbol('relayleaf-chrome')

export function provideChrome(): ChromeContext {
  const subpage = ref<SubpageChrome | null>(null)
  const ctx: ChromeContext = {
    subpage,
    setSubpage(next) {
      subpage.value = next
    },
  }
  provide(ChromeKey, ctx)
  return ctx
}

export function useChrome(): ChromeContext {
  return (
    inject(ChromeKey) ?? {
      subpage: ref<SubpageChrome | null>(null),
      setSubpage: () => {},
    }
  )
}
