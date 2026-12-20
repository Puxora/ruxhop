import type { Provider } from '../account'

// Only public login capabilities are cached. A confirmed empty list must not
// be mistaken for a first visit, and a custom center never inherits defaults.
export function createDesktopLoginOptions(
  supported: readonly Provider[],
  discover: (origin: string) => Promise<Provider[]>,
) {
  const confirmed = new Map<string, Provider[]>()
  const pending = new Map<string, Promise<Provider[]>>()
  const key = (origin: string) => 'ruxhop:desktopLoginOptions:v1:' + origin

  function initial(origin: string, official: boolean): Provider[] {
    const cached = confirmed.get(origin)
    if (cached) return cached
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(key(origin)) ?? 'null')
      if (Array.isArray(saved) && saved.every(id => supported.includes(id))) {
        const enabled = supported.filter(id => saved.includes(id))
        confirmed.set(origin, enabled)
        return enabled
      }
    } catch {
      // Storage can be unavailable in a restricted webview.
    }
    return official ? [...supported] : []
  }

  function refresh(origin: string): Promise<Provider[]> {
    const current = pending.get(origin)
    if (current) return current
    const request = discover(origin).then(result => {
      const enabled = supported.filter(id => result.includes(id))
      confirmed.set(origin, enabled)
      try {
        localStorage.setItem(key(origin), JSON.stringify(enabled))
      } catch {
        // Keep the confirmed result in memory for this process.
      }
      return enabled
    }).finally(() => pending.delete(origin))
    pending.set(origin, request)
    return request
  }

  return { initial, refresh }
}
