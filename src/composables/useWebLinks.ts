import { shallowRef, watchEffect } from 'vue'
import type { Guest } from '../wasm/ruxhop_web'
import type { LinkInfo } from '../utils/links'

// Read the established socket without dialing a peer or changing its presence.
export function useWebLinks(endpoint: () => Guest | undefined | null, ids: () => string[]) {
  const links = shallowRef<Record<string, LinkInfo>>({})
  watchEffect((clean) => {
    const ep = endpoint()
    const peers = ids()
    function update() {
      const next: Record<string, LinkInfo> = {}
      if (ep) {
        for (const id of peers) {
          try {
            const result = ep.connection_info(id)
            if (result) next[id] = JSON.parse(result)
          } catch { /* Connection closed during a directory update. */ }
        }
      }
      links.value = next
    }
    update()
    if (!ep || !peers.length) return
    const poll = window.setInterval(() => { if (!document.hidden) update() }, 750)
    document.addEventListener('visibilitychange', update)
    clean(() => {
      window.clearInterval(poll)
      document.removeEventListener('visibilitychange', update)
    })
  })
  return links
}
