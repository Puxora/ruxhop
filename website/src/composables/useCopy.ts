import { ref } from 'vue'

export function useCopy(resetMs = 1800) {
  const copiedKey = ref<string | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined

  async function copy(text: string, key = 'default') {
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      const textarea = document.createElement('textarea')
      textarea.value = text
      textarea.style.position = 'fixed'
      textarea.style.opacity = '0'
      document.body.appendChild(textarea)
      textarea.select()
      document.execCommand('copy')
      document.body.removeChild(textarea)
    }
    copiedKey.value = key
    if (timer) clearTimeout(timer)
    timer = setTimeout(() => {
      copiedKey.value = null
    }, resetMs)
  }

  return { copiedKey, copy }
}
