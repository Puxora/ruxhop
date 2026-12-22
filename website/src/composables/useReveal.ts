import type { Directive } from 'vue'

export const vReveal: Directive<HTMLElement> = {
  mounted(el) {
    el.classList.add('reveal-block')
    if (typeof window === 'undefined' || !('IntersectionObserver' in window)) {
      el.classList.add('is-visible')
      return
    }
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            el.classList.add('is-visible')
            observer.disconnect()
          }
        }
      },
      { rootMargin: '0px 0px -60px 0px', threshold: 0.08 }
    )
    observer.observe(el)
  },
}
